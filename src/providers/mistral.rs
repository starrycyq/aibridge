use async_trait::async_trait;
use futures::stream::{self, BoxStream, StreamExt};
use reqwest::Client;
use serde::Serialize;
use std::sync::{Arc, Mutex};

use crate::error::{AiError, Result};
use crate::message::*;
use crate::provider::{Provider, ProviderConfig};

#[derive(Debug, Serialize)]
struct MistralRequest {
    model: String,
    messages: Vec<ChatMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<i32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<Tool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
}

pub struct MistralProvider {
    http: Client,
    api_key: String,
    base_url: String,
}

impl MistralProvider {
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key = config.api_key.ok_or_else(|| AiError::ApiKeyMissing {
            provider: "mistral".into(),
            env_var: "MISTRAL_API_KEY".into(),
        })?;

        let base_url = config
            .base_url
            .unwrap_or_else(|| "https://api.mistral.ai/v1".into());

        Ok(Self {
            http: Client::builder()
                .timeout(std::time::Duration::from_secs(120))
                .build()
                .unwrap_or_else(|_| Client::new()),
            api_key,
            base_url,
        })
    }
}

#[async_trait]
impl Provider for MistralProvider {
    fn name(&self) -> &str {
        "mistral"
    }

    async fn chat_completions_create(
        &self,
        model: &str,
        messages: &[ChatMessage],
        tools: &[Tool],
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        _extra: Option<serde_json::Value>,
    ) -> Result<ChatCompletionResponse> {
        let req = MistralRequest {
            model: model.into(),
            messages: messages.to_vec(),
            temperature,
            max_tokens,
            tools: tools.to_vec(),
            stream: None,
        };

        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));
        let resp = self
            .http
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&req)
            .send()
            .await?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AiError::ProviderError {
                provider: "mistral".into(),
                message: format!("HTTP {status}: {body}"),
            });
        }

        let completion: ChatCompletionResponse = resp.json().await?;
        Ok(completion)
    }

    async fn achat_completions_create(
        &self,
        model: &str,
        messages: &[ChatMessage],
        tools: &[Tool],
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<ChatCompletionResponse> {
        self.chat_completions_create(model, messages, tools, temperature, max_tokens, extra)
            .await
    }

    async fn chat_completions_create_stream(
        &self,
        model: &str,
        messages: &[ChatMessage],
        tools: &[Tool],
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        _extra: Option<serde_json::Value>,
    ) -> Result<BoxStream<'static, Result<ChatCompletionChunk>>> {
        let req = MistralRequest {
            model: model.into(),
            messages: messages.to_vec(),
            temperature,
            max_tokens,
            tools: tools.to_vec(),
            stream: Some(true),
        };

        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));
        let resp = self
            .http
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&req)
            .send()
            .await?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AiError::ProviderError {
                provider: "mistral".into(),
                message: format!("HTTP {status}: {body}"),
            });
        }

        let byte_stream = resp.bytes_stream();
        // 跨包缓冲：TCP 分片可能把一行 SSE 切两半
        let buf = Arc::new(Mutex::new(bytes::BytesMut::new()));
        let parsed = byte_stream
            .map(move |chunk| match chunk {
                Ok(bytes) => {
                    let mut chunks = Vec::new();
                    {
                        let mut buf = buf.lock().unwrap();
                        buf.extend_from_slice(&bytes);
                        while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
                            let line: Vec<u8> = buf.split_to(pos).to_vec();
                            let text = String::from_utf8_lossy(&line);
                            let text = text.trim();
                            if let Some(data) = text.strip_prefix("data: ") {
                                let data = data.trim();
                                if data == "[DONE]" {
                                    continue;
                                }
                                if let Ok(chunk) = serde_json::from_str::<ChatCompletionChunk>(data)
                                {
                                    chunks.push(Ok(chunk));
                                }
                            }
                        }
                    }
                    chunks
                }
                Err(e) => vec![Err(AiError::Http(e))],
            })
            .flat_map(stream::iter);

        Ok(Box::pin(parsed))
    }

    async fn achat_completions_create_stream(
        &self,
        model: &str,
        messages: &[ChatMessage],
        tools: &[Tool],
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<BoxStream<'static, Result<ChatCompletionChunk>>> {
        self.chat_completions_create_stream(model, messages, tools, temperature, max_tokens, extra)
            .await
    }
}
