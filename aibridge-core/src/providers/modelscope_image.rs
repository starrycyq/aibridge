use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

use crate::error::{AiError, Result};
use crate::message::ImageResult;
use crate::provider::{ImageProvider, ProviderConfig};

/// ModelScope（魔搭）图像生成：POST /v1/images/generations（提交即返回 task_id）
/// 轮询 GET /v1/tasks/{task_id}（X-ModelScope-Task-Type: image_generation）直到 SUCCEED
/// 最终 output_images[0] 为图片 URL（顶层或 outputs 内层均兼容）
/// 实测：免费额度排队慢，任务耗时可达 10 分钟，轮询超时 600s
pub struct ModelScopeImageProvider {
    api_key: String,
    base_url: String,
    http: Client,
    extra_headers: HashMap<String, String>,
}

#[derive(Serialize)]
struct MsImagesRequest {
    model: String,
    prompt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    image_url: Option<serde_json::Value>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    extra: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct MsTaskResponse {
    #[serde(default)]
    task_id: Option<String>,
    task_status: String,
    /// 最终结果可能在顶层（实测），也可能在 outputs 里——两处都解析
    #[serde(default)]
    output_images: Vec<String>,
    #[serde(default)]
    outputs: MsOutputs,
}

#[derive(Deserialize, Default)]
struct MsOutputs {
    #[serde(default)]
    output_images: Vec<String>,
}

impl MsTaskResponse {
    fn image_urls(&self) -> Vec<String> {
        let mut urls = self.output_images.clone();
        urls.extend(self.outputs.output_images.clone());
        urls
    }
}

impl ModelScopeImageProvider {
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key = config.api_key.ok_or_else(|| AiError::ApiKeyMissing {
            provider: "modelscope".into(),
            env_var: "MODELSCOPE_API_KEY".into(),
        })?;
        let base_url = config
            .base_url
            .unwrap_or_else(|| "https://api-inference.modelscope.cn/v1".to_string());
        Ok(Self {
            api_key,
            base_url,
            http: Client::builder()
                .timeout(Duration::from_secs(60))
                .build()
                .map_err(reqwest::Error::from)?,
            extra_headers: config.extra_headers,
        })
    }

    /// 轮询任务直到 SUCCEED / FAILED / 超时（实测任务耗时可达数分钟）
    async fn poll_until_done(&self, task_id: &str, timeout: Duration) -> Result<MsTaskResponse> {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let resp = self
                .http
                .get(format!("{}/tasks/{}", self.base_url, task_id))
                .bearer_auth(&self.api_key)
                .header("X-ModelScope-Task-Type", "image_generation")
                .send()
                .await?;
            let status = resp.status();
            let body: MsTaskResponse = resp.json().await?;
            if !status.is_success() {
                return Err(AiError::ProviderError {
                    provider: "modelscope".into(),
                    message: format!("tasks/{} HTTP {}", task_id, status),
                });
            }

            match body.task_status.as_str() {
                "SUCCEED" => return Ok(body),
                "FAILED" => {
                    return Err(AiError::ProviderError {
                        provider: "modelscope".into(),
                        message: "image generation task failed".into(),
                    })
                }
                _ => {}
            }

            if std::time::Instant::now() >= deadline {
                return Err(AiError::ProviderError {
                    provider: "modelscope".into(),
                    message: format!("image generation timeout (task {})", task_id),
                });
            }
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
    }
}

#[async_trait]
impl ImageProvider for ModelScopeImageProvider {
    fn name(&self) -> &str {
        "modelscope"
    }

    async fn images_generations_create(
        &self,
        model: &str,
        prompt: &str,
        _size: Option<&str>,
        _n: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<ImageResult> {
        let mut body = serde_json::json!({ "model": model, "prompt": prompt });
        if let Some(e) = extra {
            if let Some(obj) = e.as_object() {
                for (k, v) in obj {
                    body[k.as_str()] = v.clone();
                }
            }
        }

        let mut builder = self
            .http
            .post(format!("{}/images/generations", self.base_url))
            .bearer_auth(&self.api_key)
            .json(&body);

        for (k, v) in &self.extra_headers {
            builder = builder.header(k, v);
        }

        let resp = builder.send().await?;
        let status = resp.status();
        let submit: MsTaskResponse = resp.json().await?;
        if !status.is_success() {
            return Err(AiError::ProviderError {
                provider: "modelscope".into(),
                message: format!("images/generations HTTP {}", status),
            });
        }
        if submit.task_status != "SUCCEED" {
            return Err(AiError::ProviderError {
                provider: "modelscope".into(),
                message: format!("image submit rejected: {}", submit.task_status),
            });
        }
        let task_id = submit.task_id.ok_or_else(|| AiError::ProviderError {
            provider: "modelscope".into(),
            message: "image submit returned no task_id".into(),
        })?;

        let done = self
            .poll_until_done(&task_id, Duration::from_secs(600))
            .await?;

        // SUCCEED 与 output_images 之间可能有极短竞态：重试几轮再报错
        let mut url = done.image_urls().into_iter().next();
        for _ in 0..5 {
            if url.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
            let retry = self
                .poll_until_done(&task_id, Duration::from_secs(30))
                .await?;
            url = retry.image_urls().into_iter().next();
        }
        let url = url.ok_or_else(|| AiError::ProviderError {
            provider: "modelscope".into(),
            message: "task SUCCEED but no output_images".into(),
        })?;

        Ok(ImageResult {
            url: Some(url),
            b64_json: None,
            task_id: Some(task_id),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ms_task_response_submit_shape() {
        // 提交响应：{"task_status":"SUCCEED","task_id":"..."}
        let r: MsTaskResponse =
            serde_json::from_str(r#"{"task_status":"SUCCEED","task_id":"t1"}"#).unwrap();
        assert_eq!(r.task_status, "SUCCEED");
        assert_eq!(r.task_id.as_deref(), Some("t1"));
        assert!(r.outputs.output_images.is_empty());
    }

    #[test]
    fn test_ms_task_response_poll_shape() {
        // 轮询响应：{"task_id":"...","task_status":"RUNNING","outputs":{}}
        let r: MsTaskResponse =
            serde_json::from_str(r#"{"task_id":"t2","task_status":"RUNNING","outputs":{}}"#)
                .unwrap();
        assert_eq!(r.task_status, "RUNNING");
        assert_eq!(r.task_id.as_deref(), Some("t2"));
    }

    #[test]
    fn test_ms_task_response_succeed_with_image() {
        // 实测最终响应形态：output_images 在顶层
        let r: MsTaskResponse = serde_json::from_str(
            r#"{"task_id":"t3","task_status":"SUCCEED","output_images":["https://x/a.png"]}"#,
        )
        .unwrap();
        assert_eq!(r.image_urls(), vec!["https://x/a.png".to_string()]);
    }

    #[test]
    fn test_ms_task_response_succeed_outputs_fallback() {
        // outputs 内层的兼容形态
        let r: MsTaskResponse = serde_json::from_str(
            r#"{"task_id":"t4","task_status":"SUCCEED","outputs":{"output_images":["https://x/b.png"]}}"#,
        )
        .unwrap();
        assert_eq!(r.image_urls(), vec!["https://x/b.png".to_string()]);
    }
}
