use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

use crate::error::{AiError, Result};
use crate::message::VideoResult;
use crate::provider::{ProviderConfig, VideoProvider};

/// 天翼 Xing-Video 视频生成：POST /v1/services/aigc/video-generation/video-synthesis（异步）
/// 轮询 GET /v1/tasks/{task_id}，成功时 output.video_url 为相对路径
/// 需拼接 https://api-maas.teleai.com.cn/aipaas-file/lm 前缀下载
pub struct TeleaiVideoProvider {
    api_key: String,
    base_url: String,
    http: Client,
    extra_headers: HashMap<String, String>,
}

#[derive(Serialize)]
struct VideoSubmitRequest<'a> {
    model: &'a str,
    input: VideoInput<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    parameters: Option<VideoParameters>,
}

#[derive(Serialize)]
struct VideoInput<'a> {
    prompt: &'a str,
}

#[derive(Serialize)]
struct VideoParameters {
    #[serde(skip_serializing_if = "Option::is_none")]
    resolution: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ratio: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration: Option<f64>,
}

#[derive(Deserialize)]
struct VideoSubmitResponse {
    output: Option<VideoOutput>,
}

#[derive(Deserialize)]
struct VideoOutput {
    task_id: Option<String>,
    #[serde(default)]
    task_status: Option<String>,
}

#[derive(Deserialize)]
struct VideoPollResponse {
    output: Option<VideoPollOutput>,
}

#[derive(Deserialize)]
struct VideoPollOutput {
    #[serde(default)]
    task_id: Option<String>,
    #[serde(default)]
    task_status: Option<String>,
    #[serde(default)]
    video_url: Option<String>,
}

impl TeleaiVideoProvider {
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key = config.api_key.ok_or_else(|| AiError::ApiKeyMissing {
            provider: "teleai".into(),
            env_var: "TELEAI_API_KEY".into(),
        })?;
        let base_url = config
            .base_url
            .unwrap_or_else(|| "https://api-maas.teleai.com.cn/v1".to_string())
            .trim_end_matches('/')
            .to_string();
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

#[async_trait]
impl VideoProvider for TeleaiVideoProvider {
    fn name(&self) -> &str {
        "teleai"
    }

    async fn videos_create(
        &self,
        model: &str,
        prompt: &str,
        _mode: Option<&str>,
        _duration: Option<&str>,
        _size: Option<&str>,
        extra: Option<serde_json::Value>,
    ) -> Result<VideoResult> {
        // 天翼视频：duration 用 f64，resolution/ratio 在 parameters
        let mut params = VideoParameters {
            resolution: Some("720P".to_string()),
            ratio: Some("16:9".to_string()),
            duration: Some(5.0),
        };
        if let Some(e) = extra {
            if let Some(obj) = e.as_object() {
                for (k, v) in obj {
                    match k.as_str() {
                        "resolution" => {
                            if let Some(s) = v.as_str() {
                                params.resolution = Some(s.to_string());
                            }
                        }
                        "ratio" => {
                            if let Some(s) = v.as_str() {
                                params.ratio = Some(s.to_string());
                            }
                        }
                        "duration" => {
                            if let Some(f) = v.as_f64() {
                                params.duration = Some(f);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        let req = VideoSubmitRequest {
            model,
            input: VideoInput { prompt },
            parameters: Some(params),
        };

        let mut builder = self
            .http
            .post(format!(
                "{}/services/aigc/video-generation/video-synthesis",
                self.base_url
            ))
            .bearer_auth(&self.api_key)
            .json(&req);

        for (k, v) in &self.extra_headers {
            builder = builder.header(k, v);
        }

        let resp = builder.send().await?;
        let status = resp.status();
        let submit: VideoSubmitResponse = resp.json().await?;
        if !status.is_success() {
            return Err(AiError::ProviderError {
                provider: "teleai".into(),
                message: format!("video-synthesis HTTP {}", status),
            });
        }

        let task_id =
            submit
                .output
                .and_then(|o| o.task_id)
                .ok_or_else(|| AiError::ProviderError {
                    provider: "teleai".into(),
                    message: "video submit returned no task_id".into(),
                })?;

        Ok(VideoResult {
            video_id: Some(task_id),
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
            .get(format!("{}/tasks/{}", self.base_url, video_id))
            .bearer_auth(&self.api_key)
            .send()
            .await?;
        let status = resp.status();
        let poll: VideoPollResponse = resp.json().await?;
        if !status.is_success() {
            return Err(AiError::ProviderError {
                provider: "teleai".into(),
                message: format!("tasks/{} HTTP {}", video_id, status),
            });
        }

        let output = poll.output;
        let task_status = output
            .as_ref()
            .and_then(|o| o.task_status.clone())
            .unwrap_or_default();

        let url = if task_status == "SUCCEEDED" {
            output.and_then(|o| o.video_url)
        } else {
            None
        };

        Ok(VideoResult {
            video_id: Some(video_id.to_string()),
            status: Some(task_status),
            url,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_video_submit_response_shape() {
        let r: VideoSubmitResponse =
            serde_json::from_str(r#"{"output":{"task_id":"t1","task_status":"PENDING"}}"#).unwrap();
        assert_eq!(r.output.as_ref().unwrap().task_id.as_deref(), Some("t1"));
    }

    #[test]
    fn test_video_poll_response_shape() {
        let r: VideoPollResponse = serde_json::from_str(
            r#"{"output":{"task_id":"t1","task_status":"SUCCEEDED","video_url":"4acca614dd1a489483064a2c7452d777_video.mp4"}}"#,
        )
        .unwrap();
        assert_eq!(
            r.output.as_ref().unwrap().task_status.as_deref(),
            Some("SUCCEEDED")
        );
        assert_eq!(
            r.output.as_ref().unwrap().video_url.as_deref(),
            Some("4acca614dd1a489483064a2c7452d777_video.mp4")
        );
    }
}
