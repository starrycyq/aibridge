use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

use crate::error::{AiError, Result};
use crate::message::ImageResult;
use crate::provider::{ImageProvider, ProviderConfig};

/// Agnes 图像生成（OpenAI 兼容：POST {base}/images/generations，同步返回 url / b64_json）
pub struct AgnesImageProvider {
    api_key: String,
    base_url: String,
    http: Client,
    extra_headers: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct ImagesResponse {
    #[serde(default)]
    data: Vec<ImageData>,
    #[serde(default)]
    task_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ImageData {
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    b64_json: Option<String>,
}

#[derive(Serialize)]
struct ImagesRequest {
    model: String,
    prompt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    n: Option<i32>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    extra: Option<serde_json::Value>,
}

/// 纯函数：从上游 ImagesResponse 映射结果（可单测）
pub(crate) fn map_images_response(
    data: Vec<ImageData>,
    task_id: Option<String>,
) -> Result<ImageResult> {
    let first = data
        .into_iter()
        .next()
        .ok_or_else(|| AiError::ProviderError {
            provider: "agnes".into(),
            message: "images/generations returned no data".into(),
        })?;
    Ok(ImageResult {
        url: first.url,
        b64_json: first.b64_json,
        task_id,
    })
}

impl AgnesImageProvider {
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
                .timeout(Duration::from_secs(300))
                .build()
                .map_err(reqwest::Error::from)?,
            extra_headers: config.extra_headers,
        })
    }
}

#[async_trait]
impl ImageProvider for AgnesImageProvider {
    fn name(&self) -> &str {
        "agnes"
    }

    async fn images_generations_create(
        &self,
        model: &str,
        prompt: &str,
        size: Option<&str>,
        n: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<ImageResult> {
        let req = ImagesRequest {
            model: model.to_string(),
            prompt: prompt.to_string(),
            size: size.map(|s| s.to_string()),
            n,
            extra,
        };

        let mut builder = self
            .http
            .post(format!("{}/images/generations", self.base_url))
            .bearer_auth(&self.api_key)
            .json(&req);

        for (k, v) in &self.extra_headers {
            builder = builder.header(k, v);
        }

        let resp = builder.send().await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AiError::ProviderError {
                provider: "agnes".into(),
                message: format!("images/generations HTTP {}: {}", status.as_u16(), body),
            });
        }

        let parsed: ImagesResponse = resp.json().await?;
        map_images_response(parsed.data, parsed.task_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_images_response_url() {
        let data = vec![ImageData {
            url: Some("https://x/a.png".into()),
            b64_json: None,
        }];
        let r = map_images_response(data, Some("task-1".into())).unwrap();
        assert_eq!(r.url.as_deref(), Some("https://x/a.png"));
        assert!(r.b64_json.is_none());
        assert_eq!(r.task_id.as_deref(), Some("task-1"));
    }

    #[test]
    fn test_map_images_response_b64() {
        let data = vec![ImageData {
            url: None,
            b64_json: Some("AAA".into()),
        }];
        let r = map_images_response(data, None).unwrap();
        assert!(r.url.is_none());
        assert_eq!(r.b64_json.as_deref(), Some("AAA"));
    }

    #[test]
    fn test_map_images_response_empty_is_error() {
        assert!(map_images_response(vec![], None).is_err());
    }
}
