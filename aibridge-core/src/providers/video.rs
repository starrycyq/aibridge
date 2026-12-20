use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

use crate::error::{AiError, Result};
use crate::message::VideoResult;
use crate::provider::{ProviderConfig, VideoProvider};

/// Agnes 视频生成（POST {base}/videos 异步提交，GET {base}/videos/{id} 轮询）
pub struct AgnesVideoProvider {
    api_key: String,
    base_url: String,
    http: Client,
    extra_headers: HashMap<String, String>,
}

#[derive(Serialize)]
struct VideosRequest {
    model: String,
    prompt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<String>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    extra: Option<serde_json::Value>,
}

impl AgnesVideoProvider {
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key = config.api_key.ok_or_else(|| AiError::ApiKeyMissing {
            provider: "agnes".into(),
            env_var: "AGNES_API_KEY".into(),
        })?;
        let base_url = config
            .base_url
            .unwrap_or_else(|| "https://apihub.agnes-ai.com/v1".to_string());
        Ok(Self {
            api_key,
            base_url,
            http: Client::builder()
                .timeout(Duration::from_secs(120))
                .build()
                .map_err(reqwest::Error::from)?,
            extra_headers: config.extra_headers,
        })
    }
}

/// 上游业务错误（如 video_queue_full）：HTTP 可能仍是 200，靠 code 字段识别
fn check_business_error(body: &serde_json::Value) -> Result<()> {
    if let Some(code) = body.get("code").and_then(|c| c.as_str()) {
        if code != "success" && !code.is_empty() {
            let msg = body
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or(code)
                .to_string();
            return Err(AiError::ProviderError {
                provider: "agnes".into(),
                message: format!("video submit rejected [{}]: {}", code, msg),
            });
        }
    }
    Ok(())
}

/// 从提交响应里提取 video_id（兼容常见形态：data.task_id / task_id / id / data.id）
fn extract_video_id(body: &serde_json::Value) -> Option<String> {
    for path in [
        &["data", "task_id"][..],
        &["task_id"][..],
        &["id"][..],
        &["data", "id"][..],
        &["data", "video_id"][..],
        &["video_id"][..],
    ] {
        if let Some(v) = path.iter().try_fold(body, |acc, k| acc.get(*k)) {
            if let Some(s) = v.as_str() {
                if !s.is_empty() {
                    return Some(s.to_string());
                }
            }
        }
    }
    None
}

/// 从轮询响应里提取（status, url），兼容常见形态
fn extract_poll_fields(body: &serde_json::Value) -> (Option<String>, Option<String>) {
    let status = body
        .get("status")
        .and_then(|s| s.as_str())
        .or_else(|| {
            body.get("data")
                .and_then(|d| d.get("status"))
                .and_then(|s| s.as_str())
        })
        .map(|s| s.to_string());

    let url = body
        .get("url")
        .and_then(|u| u.as_str())
        .or_else(|| {
            body.get("data")
                .and_then(|d| d.get("url"))
                .and_then(|u| u.as_str())
        })
        .or_else(|| {
            body.get("video")
                .and_then(|v| v.get("url"))
                .and_then(|u| u.as_str())
        })
        .map(|u| u.to_string());

    (status, url)
}

#[async_trait]
impl VideoProvider for AgnesVideoProvider {
    fn name(&self) -> &str {
        "agnes"
    }

    async fn videos_create(
        &self,
        model: &str,
        prompt: &str,
        mode: Option<&str>,
        duration: Option<&str>,
        size: Option<&str>,
        extra: Option<serde_json::Value>,
    ) -> Result<VideoResult> {
        let req = VideosRequest {
            model: model.to_string(),
            prompt: prompt.to_string(),
            mode: mode.map(|m| m.to_string()),
            duration: duration.map(|d| d.to_string()),
            size: size.map(|s| s.to_string()),
            extra,
        };

        let mut builder = self
            .http
            .post(format!("{}/videos", self.base_url))
            .bearer_auth(&self.api_key)
            .json(&req);

        for (k, v) in &self.extra_headers {
            builder = builder.header(k, v);
        }

        let resp = builder.send().await?;
        let status = resp.status();
        let body: serde_json::Value = resp.json().await?;
        if !status.is_success() {
            return Err(AiError::ProviderError {
                provider: "agnes".into(),
                message: format!("videos HTTP {}: {}", status.as_u16(), body),
            });
        }
        check_business_error(&body)?;

        let video_id = extract_video_id(&body).ok_or_else(|| AiError::ProviderError {
            provider: "agnes".into(),
            message: "videos submit returned no video id (response shape unknown?)".into(),
        })?;

        Ok(VideoResult {
            video_id: Some(video_id),
            status: Some("queued".to_string()),
            url: None,
        })
    }

    async fn videos_get(
        &self,
        video_id: &str,
        _extra: Option<serde_json::Value>,
    ) -> Result<VideoResult> {
        let resp = self
            .http
            .get(format!("{}/videos/{}", self.base_url, video_id))
            .bearer_auth(&self.api_key)
            .send()
            .await?;
        let status = resp.status();
        let body: serde_json::Value = resp.json().await?;
        if !status.is_success() {
            return Err(AiError::ProviderError {
                provider: "agnes".into(),
                message: format!("videos/{} HTTP {}: {}", video_id, status.as_u16(), body),
            });
        }

        let (status, url) = extract_poll_fields(&body);
        Ok(VideoResult {
            video_id: Some(video_id.to_string()),
            status,
            url,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_video_id_shapes() {
        // data.task_id
        assert_eq!(
            extract_video_id(&serde_json::json!({"data":{"task_id":"t1"}})),
            Some("t1".to_string())
        );
        // task_id 顶层
        assert_eq!(
            extract_video_id(&serde_json::json!({"task_id":"t2"})),
            Some("t2".to_string())
        );
        // id 顶层
        assert_eq!(
            extract_video_id(&serde_json::json!({"id":"t3"})),
            Some("t3".to_string())
        );
        // 无 id
        assert_eq!(
            extract_video_id(&serde_json::json!({"code":"success"})),
            None
        );
    }

    #[test]
    fn test_extract_poll_fields() {
        let (s, u) =
            extract_poll_fields(&serde_json::json!({"status":"succeeded","url":"https://x/v.mp4"}));
        assert_eq!(s.as_deref(), Some("succeeded"));
        assert_eq!(u.as_deref(), Some("https://x/v.mp4"));

        let (s, u) = extract_poll_fields(&serde_json::json!({"data":{"status":"running"}}));
        assert_eq!(s.as_deref(), Some("running"));
        assert!(u.is_none());
    }

    #[test]
    fn test_check_business_error_queue_full() {
        let err = check_business_error(&serde_json::json!({
            "code":"video_queue_full","message":"video queue is full, please retry later"
        }))
        .unwrap_err();
        match err {
            AiError::ProviderError { message, .. } => {
                assert!(message.contains("video_queue_full"));
                assert!(message.contains("retry later"));
            }
            _ => panic!("expected ProviderError"),
        }

        // code=success 不报错
        assert!(check_business_error(&serde_json::json!({"code":"success"})).is_ok());
        // 无 code 字段不报错
        assert!(check_business_error(&serde_json::json!({"id":"t1"})).is_ok());
    }
}
