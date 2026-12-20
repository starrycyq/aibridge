use async_trait::async_trait;
use futures::stream::{self, BoxStream, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

use crate::error::{AiError, Result};
use crate::message::*;
use crate::provider::{Provider, ProviderConfig};

#[derive(Debug, Serialize)]
struct AnthropicRequest {
    model: String,
    max_tokens: i32,
    messages: Vec<AnthropicMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<AnthropicTool>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    extra: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AnthropicMessage {
    role: String,
    content: serde_json::Value,
}

#[derive(Debug, Serialize)]
struct AnthropicTool {
    name: String,
    description: String,
    input_schema: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct AnthropicResponse {
    id: String,
    #[serde(default)]
    content: Vec<ContentBlock>,
    #[serde(default)]
    stop_reason: Option<String>,
    #[serde(default)]
    usage: Option<UsageInfo>,
    #[serde(default)]
    model: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ContentBlock {
    #[serde(rename = "type")]
    block_type: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    input: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct UsageInfo {
    #[serde(default)]
    input_tokens: i32,
    #[serde(default)]
    output_tokens: i32,
}

pub struct AnthropicProvider {
    http: Client,
    api_key: String,
    base_url: String,
}

impl AnthropicProvider {
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key = config.api_key
            .ok_or_else(|| AiError::ApiKeyMissing {
                provider: "anthropic".into(),
                env_var: "ANTHROPIC_API_KEY".into(),
            })?;

        let base_url = config.base_url.unwrap_or_else(|| "https://api.anthropic.com".into());

        Ok(Self {
            http: Client::builder()
                .timeout(std::time::Duration::from_secs(120))
                .build()
                .unwrap_or_else(|_| Client::new()),
            api_key,
            base_url,
        })
    }

    fn convert_messages(messages: &[ChatMessage]) -> (Option<String>, Vec<AnthropicMessage>) {
        let mut system = None;
        let mut converted = Vec::new();

        for msg in messages {
            match msg.role.as_str() {
                "system" => {
                    system = match system {
                        Some(s) => Some(format!("{}\n\n{}", s, msg.content.clone().unwrap_or_default())),
                        None => msg.content.clone(),
                    };
                }
                "user" => {
                    converted.push(AnthropicMessage {
                        role: "user".into(),
                        content: serde_json::to_value(&msg.content).unwrap_or(serde_json::Value::Null),
                    });
                }
                "assistant" => {
                    if let Some(tool_calls) = &msg.tool_calls {
                        let mut blocks: Vec<serde_json::Value> = Vec::new();
                        if let Some(content) = &msg.content {
                            blocks.push(serde_json::json!({"type": "text", "text": content}));
                        }
                        for tc in tool_calls {
                            blocks.push(serde_json::json!({
                                "type": "tool_use",
                                "id": tc.id,
                                "name": tc.function.name,
                                "input": serde_json::from_str::<serde_json::Value>(&tc.function.arguments)
                                    .unwrap_or(serde_json::json!({}))
                            }));
                        }
                        converted.push(AnthropicMessage {
                            role: "assistant".into(),
                            content: serde_json::Value::Array(blocks),
                        });
                    } else {
                        converted.push(AnthropicMessage {
                            role: "assistant".into(),
                            content: serde_json::to_value(&msg.content).unwrap_or(serde_json::Value::Null),
                        });
                    }
                }
                "tool" => {
                    converted.push(AnthropicMessage {
                        role: "user".into(),
                        content: serde_json::json!([{
                            "type": "tool_result",
                            "tool_use_id": msg.tool_call_id,
                            "content": msg.content
                        }]),
                    });
                }
                _ => {}
            }
        }

        (system, converted)
    }

    fn convert_tools(tools: &[Tool]) -> Vec<AnthropicTool> {
        tools.iter().filter(|t| t.tool_type == "function").map(|t| {
            AnthropicTool {
                name: t.function.name.clone(),
                description: t.function.description.clone(),
                input_schema: t.function.parameters.clone(),
            }
        }).collect()
    }

    fn normalize_response(resp: AnthropicResponse) -> ChatCompletionResponse {
        let mut text_content = String::new();
        let mut tool_calls = Vec::new();

        for block in &resp.content {
            match block.block_type.as_str() {
                "text" => {
                    if let Some(text) = &block.text {
                        text_content.push_str(text);
                    }
                }
                "tool_use" => {
                    tool_calls.push(ToolCall {
                        id: block.id.clone().unwrap_or_default(),
                        call_type: "function".into(),
                        function: Function {
                            name: block.name.clone().unwrap_or_default(),
                            arguments: serde_json::to_string(
                                &block.input.clone().unwrap_or(serde_json::json!({}))
                            ).unwrap_or_default(),
                        },
                    });
                }
                _ => {}
            }
        }

        let finish_reason = match resp.stop_reason.as_deref() {
            Some("end_turn") => Some("stop".into()),
            Some("max_tokens") => Some("length".into()),
            Some("tool_use") => Some("tool_calls".into()),
            other => other.map(|s| s.to_string()),
        };

        ChatCompletionResponse {
            id: resp.id,
            object: "chat.completion".into(),
            created: chrono::Utc::now().timestamp(),
            model: resp.model.unwrap_or_default(),
            choices: vec![Choice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".into(),
                    content: if text_content.is_empty() { None } else { Some(text_content) },
                    tool_calls: if tool_calls.is_empty() { None } else { Some(tool_calls) },
                    tool_call_id: None,
                    name: None,
                    refusal: None,
                },
                finish_reason,
            }],
            usage: resp.usage.map(|u| Usage {
                prompt_tokens: Some(u.input_tokens),
                completion_tokens: Some(u.output_tokens),
                total_tokens: Some(u.input_tokens + u.output_tokens),
                completion_tokens_details: None,
                prompt_tokens_details: None,
            }),
            intermediate_responses: None,
            tool_policy_events: None,
            tool_events: None,
        }
    }
}

#[async_trait]
impl Provider for AnthropicProvider {
    fn name(&self) -> &str {
        "anthropic"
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
        let (system, converted_messages) = Self::convert_messages(messages);
        let converted_tools = Self::convert_tools(tools);

        let req = AnthropicRequest {
            model: model.into(),
            max_tokens: max_tokens.unwrap_or(4096),
            messages: converted_messages,
            system,
            temperature,
            stream: None,
            tools: converted_tools,
            extra,
        };

        let url = format!("{}/v1/messages", self.base_url.trim_end_matches('/'));
        let resp = self.http.post(&url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("Content-Type", "application/json")
            .json(&req)
            .send()
            .await?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AiError::ProviderError {
                provider: "anthropic".into(),
                message: format!("HTTP {status}: {body}"),
            });
        }

        let raw: AnthropicResponse = resp.json().await?;
        Ok(Self::normalize_response(raw))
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
        self.chat_completions_create(model, messages, tools, temperature, max_tokens, extra).await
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
        let (system, converted_messages) = Self::convert_messages(messages);
        let converted_tools = Self::convert_tools(tools);

        let req = AnthropicRequest {
            model: model.into(),
            max_tokens: max_tokens.unwrap_or(4096),
            messages: converted_messages,
            system,
            temperature,
            stream: Some(true),
            tools: converted_tools,
            extra,
        };

        let url = format!("{}/v1/messages", self.base_url.trim_end_matches('/'));
        let resp = self.http.post(&url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("Content-Type", "application/json")
            .json(&req)
            .send()
            .await?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AiError::ProviderError {
                provider: "anthropic".into(),
                message: format!("HTTP {status}: {body}"),
            });
        }

        let byte_stream = resp.bytes_stream();
        // 跨包缓冲：TCP 分片可能把一行 SSE 切两半，按包 lines() 会丢整段 JSON。
        let buf = Arc::new(Mutex::new(bytes::BytesMut::new()));
        let parsed = byte_stream
            .map(move |chunk| {
                match chunk {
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
                                    if data.starts_with('{') {
                                        if let Ok(anthropic_event) = serde_json::from_str::<AnthropicStreamEvent>(data) {
                                            if let Some(chunk) = Self::convert_stream_event(&anthropic_event) {
                                                chunks.push(Ok(chunk));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        chunks
                    }
                    Err(e) => vec![Err(AiError::Http(e))],
                }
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
        self.chat_completions_create_stream(model, messages, tools, temperature, max_tokens, extra).await
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
#[allow(dead_code)]
enum AnthropicStreamEvent {
    #[serde(rename = "content_block_start")]
    ContentBlockStart {
        index: i32,
        content_block: ContentBlock,
    },
    #[serde(rename = "content_block_delta")]
    ContentBlockDelta {
        index: i32,
        delta: ContentDelta,
    },
    #[serde(rename = "content_block_stop")]
    ContentBlockStop { index: i32 },
    #[serde(rename = "message_delta")]
    MessageDelta { delta: MessageDeltaInfo, usage: Option<UsageInfo> },
    #[serde(rename = "message_start")]
    MessageStart { message: serde_json::Value },
    #[serde(rename = "message_stop")]
    MessageStop,
    #[serde(rename = "ping")]
    Ping,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
#[allow(dead_code)]
enum ContentDelta {
    Text { text: String },
    InputJson { partial_json: String },
    Other(serde_json::Value),
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct MessageDeltaInfo {
    #[serde(default)]
    stop_reason: Option<String>,
    #[serde(default)]
    stop_sequence: Option<String>,
}

impl AnthropicProvider {
    fn convert_stream_event(event: &AnthropicStreamEvent) -> Option<ChatCompletionChunk> {
        match event {
            AnthropicStreamEvent::ContentBlockStart { content_block, .. } => {
                if content_block.block_type == "tool_use" {
                    Some(ChatCompletionChunk {
                        id: uuid::Uuid::new_v4().to_string(),
                        object: "chat.completion.chunk".into(),
                        created: chrono::Utc::now().timestamp(),
                        model: String::new(),
                        choices: vec![StreamChoice {
                            index: 0,
                            delta: Delta {
                                role: Some("assistant".into()),
                                content: None,
                                tool_calls: Some(vec![ToolCall {
                                    id: content_block.id.clone().unwrap_or_default(),
                                    call_type: "function".into(),
                                    function: Function {
                                        name: content_block.name.clone().unwrap_or_default(),
                                        arguments: String::new(),
                                    },
                                }]),
                            },
                            finish_reason: None,
                        }],
                    })
                } else {
                    None
                }
            }
            AnthropicStreamEvent::ContentBlockDelta { delta, .. } => {
                match delta {
                    ContentDelta::Text { text } => {
                        Some(ChatCompletionChunk {
                            id: uuid::Uuid::new_v4().to_string(),
                            object: "chat.completion.chunk".into(),
                            created: chrono::Utc::now().timestamp(),
                            model: String::new(),
                            choices: vec![StreamChoice {
                                index: 0,
                                delta: Delta {
                                    role: Some("assistant".into()),
                                    content: Some(text.clone()),
                                    tool_calls: None,
                                },
                                finish_reason: None,
                            }],
                        })
                    }
                    ContentDelta::InputJson { partial_json } => {
                        Some(ChatCompletionChunk {
                            id: uuid::Uuid::new_v4().to_string(),
                            object: "chat.completion.chunk".into(),
                            created: chrono::Utc::now().timestamp(),
                            model: String::new(),
                            choices: vec![StreamChoice {
                                index: 0,
                                delta: Delta {
                                    role: None,
                                    content: None,
                                    tool_calls: Some(vec![ToolCall {
                                        id: String::new(),
                                        call_type: "function".into(),
                                        function: Function {
                                            name: String::new(),
                                            arguments: partial_json.clone(),
                                        },
                                    }]),
                                },
                                finish_reason: None,
                            }],
                        })
                    }
                    _ => None,
                }
            }
            AnthropicStreamEvent::MessageDelta { delta, .. } => {
                Some(ChatCompletionChunk {
                    id: uuid::Uuid::new_v4().to_string(),
                    object: "chat.completion.chunk".into(),
                    created: chrono::Utc::now().timestamp(),
                    model: String::new(),
                    choices: vec![StreamChoice {
                        index: 0,
                        delta: Delta {
                            role: None,
                            content: None,
                            tool_calls: None,
                        },
                        finish_reason: delta.stop_reason.clone().or(Some("stop".into())),
                    }],
                })
            }
            _ => None,
        }
    }
}
