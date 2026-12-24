use async_trait::async_trait;
use futures::stream::{self, BoxStream, StreamExt};
use reqwest::Client;
use serde::Serialize;
use std::collections::HashMap;

use crate::error::{AiError, Result};
use crate::message::*;
use crate::provider::Provider;

#[derive(Debug, Serialize)]
struct OaiRequest {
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
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    extra: Option<serde_json::Value>,
}

pub struct OpenAiCompatProvider {
    name: String,
    base_url: String,
    api_key: String,
    http: Client,
    extra_headers: HashMap<String, String>,
}

/// 解析一行 SSE（"data: {...}"），返回 chunk；[DONE] 与非 data 行返回 None。
fn parse_sse_line(line: &[u8]) -> Option<ChatCompletionChunk> {
    let text = String::from_utf8_lossy(line);
    let text = text.trim();
    let data = text.strip_prefix("data: ")?;
    let data = data.trim();
    if data == "[DONE]" {
        return None;
    }
    serde_json::from_str::<ChatCompletionChunk>(data).ok()
}

impl OpenAiCompatProvider {
    pub fn new(
        name: &str,
        base_url: String,
        api_key: String,
        extra_headers: HashMap<String, String>,
    ) -> Result<Self> {
        Ok(Self {
            name: name.into(),
            base_url,
            api_key,
            http: Client::builder()
                .danger_accept_invalid_certs(false)
                .timeout(std::time::Duration::from_secs(120))
                .build()
                .map_err(reqwest::Error::from)?,
            extra_headers,
        })
    }

    fn build_request(
        &self,
        model: &str,
        messages: &[ChatMessage],
        tools: &[Tool],
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        stream: bool,
        extra: Option<serde_json::Value>,
    ) -> OaiRequest {
        OaiRequest {
            model: model.into(),
            messages: messages.to_vec(),
            temperature,
            max_tokens,
            tools: tools.to_vec(),
            stream: if stream { Some(true) } else { None },
            extra,
        }
    }

    async fn send_request(&self, req: &OaiRequest, _stream: bool) -> Result<reqwest::Response> {
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));

        let mut builder = self
            .http
            .post(&url)
            .header("Content-Type", "application/json");

        if !self.api_key.is_empty() {
            builder = builder.header("Authorization", format!("Bearer {}", self.api_key));
        }

        for (k, v) in &self.extra_headers {
            builder = builder.header(k, v);
        }

        let resp = builder.json(req).send().await?;
        let status = resp.status();

        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AiError::ProviderError {
                provider: self.name.clone(),
                message: format!("HTTP {status}: {body}"),
            });
        }

        Ok(resp)
    }
}

#[async_trait]
impl Provider for OpenAiCompatProvider {
    fn name(&self) -> &str {
        &self.name
    }

    async fn chat_completions_create(
        &self,
        model: &str,
        messages: &[ChatMessage],
        tools: &[Tool],
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<ChatCompletionResponse> {
        let req = self.build_request(
            model,
            messages,
            tools,
            temperature,
            max_tokens,
            false,
            extra,
        );
        let resp = self.send_request(&req, false).await?;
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
        extra: Option<serde_json::Value>,
    ) -> Result<BoxStream<'static, Result<ChatCompletionChunk>>> {
        let req = self.build_request(model, messages, tools, temperature, max_tokens, true, extra);
        let resp = self.send_request(&req, true).await?;

        let byte_stream = resp.bytes_stream();
        // 跨包缓冲：TCP 分片可能把一行 SSE 切两半，按包 lines() 会丢整段 JSON。
        // Arc<Mutex<BytesMut>> 随流一起存活，按行解析。
        let buf = std::sync::Arc::new(std::sync::Mutex::new(bytes::BytesMut::new()));
        let parsed = byte_stream
            .map(move |chunk| match chunk {
                Ok(bytes) => {
                    let mut chunks = Vec::new();
                    {
                        let mut buf = buf.lock().unwrap();
                        buf.extend_from_slice(&bytes);
                        while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
                            let line: Vec<u8> = buf.split_to(pos).to_vec();
                            if let Some(data) = parse_sse_line(&line) {
                                chunks.push(Ok(data));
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
