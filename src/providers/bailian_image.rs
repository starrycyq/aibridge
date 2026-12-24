use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

use crate::error::{AiError, Result};
use crate::message::ImageResult;
use crate::provider::{ImageProvider, ProviderConfig};

/// 阿里云百炼（通义万相/qwen-image）图像生成：同步端点
/// POST {base}/services/aigc/multimodal-generation/generation（兼容端点 /v1/images/generations 不支持生图）
/// 请求体：{model, input:{messages:[{role:user, content:[{text:prompt}]}], parameters:{size, n}}
/// 响应：output.choices[0].message.content[0].image = 图片 URL
pub struct BailianImageProvider {
    api_key: String,
    /// https://dashscope.aliyuncs.com（去掉 /v1，native 端点在 /api/v1 下）
    base_url: String,
    http: Client,
    extra_headers: HashMap<String, String>,
}

#[derive(Serialize)]
struct BailianImagesRequest {
    model: String,
    input: BailianInput,
    #[serde(skip_serializing_if = "Option::is_none")]
    parameters: Option<BailianParameters>,
}

#[derive(Serialize)]
struct BailianInput {
    messages: Vec<BailianMessage>,
}

#[derive(Serialize)]
struct BailianMessage {
    role: String,
    content: Vec<BailianContent>,
}

#[derive(Serialize)]
struct BailianContent {
    text: String,
}

#[derive(Serialize)]
struct BailianParameters {
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    n: Option<i32>,
}

#[derive(Deserialize)]
struct BailianResponse {
    output: Option<BailianOutput>,
}

#[derive(Deserialize)]
struct BailianOutput {
    choices: Option<Vec<BailianChoice>>,
}

#[derive(Deserialize)]
struct BailianChoice {
    message: Option<BailianMessageOut>,
}

#[derive(Deserialize)]
struct BailianMessageOut {
    content: Option<Vec<BailianContentOut>>,
}

#[derive(Deserialize)]
struct BailianContentOut {
    #[serde(default)]
    image: Option<String>,
}

impl BailianImageProvider {
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key = config.api_key.ok_or_else(|| AiError::ApiKeyMissing {
            provider: "tongyi".into(),
            env_var: "DASHSCOPE_API_KEY".into(),
        })?;
        // 配置里的 base_url 带 /v1（OpenAI 兼容用），native 端点要剥掉
        let base_url = config
            .base_url
            .unwrap_or_else(|| "https://dashscope.aliyuncs.com/v1".to_string())
            .trim_end_matches('/')
            .trim_end_matches("/v1")
            .trim_end_matches("/compatible-mode")
            .to_string();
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
impl ImageProvider for BailianImageProvider {
    fn name(&self) -> &str {
        "tongyi"
    }

    async fn images_generations_create(
        &self,
        model: &str,
        prompt: &str,
        size: Option<&str>,
        n: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<ImageResult> {
        let req = BailianImagesRequest {
            model: model.to_string(),
            input: BailianInput {
                messages: vec![BailianMessage {
                    role: "user".to_string(),
                    content: vec![BailianContent {
                        text: prompt.to_string(),
                    }],
                }],
            },
            parameters: Some(BailianParameters {
                size: size.map(|s| s.to_string()),
                n,
            }),
        };

        let mut builder = self
            .http
            .post(format!(
                "{}/api/v1/services/aigc/multimodal-generation/generation",
                self.base_url
            ))
            .bearer_auth(&self.api_key)
            .json(&req);

        for (k, v) in &self.extra_headers {
            builder = builder.header(k, v);
        }

        let resp = builder.send().await?;
        let status = resp.status();
        let body: BailianResponse = resp.json().await?;
        if !status.is_success() {
            return Err(AiError::ProviderError {
                provider: "tongyi".into(),
                message: format!("multimodal-generation HTTP {}", status),
            });
        }

        let image = body
            .output
            .and_then(|o| o.choices)
            .and_then(|cs| cs.into_iter().next())
            .and_then(|c| c.message)
            .and_then(|m| m.content)
            .and_then(|cs| cs.into_iter().next())
            .and_then(|c| c.image)
            .ok_or_else(|| AiError::ProviderError {
                provider: "tongyi".into(),
                message: "multimodal-generation returned no image".into(),
            })?;

        Ok(ImageResult {
            url: Some(image),
            b64_json: None,
            task_id: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bailian_response_shape() {
        // 实测响应：output.choices[0].message.content[0].image
        let r: BailianResponse = serde_json::from_str(
            r#"{"output":{"choices":[{"message":{"content":[{"image":"https://x/a.png"}]}}]}}"#,
        )
        .unwrap();
        let url = r
            .output
            .and_then(|o| o.choices)
            .and_then(|cs| cs.into_iter().next())
            .and_then(|c| c.message)
            .and_then(|m| m.content)
            .and_then(|cs| cs.into_iter().next())
            .and_then(|c| c.image);
        assert_eq!(url.as_deref(), Some("https://x/a.png"));
    }

    #[test]
    fn test_base_url_strips_v1() {
        let mut config = ProviderConfig::default();
        config.api_key = Some("sk-test".into());
        config.base_url = Some("https://dashscope.aliyuncs.com/v1".into());
        let p = BailianImageProvider::new(config).unwrap();
        assert!(!p.base_url.ends_with("/v1"));
    }
}
