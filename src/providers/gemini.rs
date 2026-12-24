use async_trait::async_trait;
use futures::stream::{self, BoxStream, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

use crate::error::{AiError, Result};
use crate::message::*;
use crate::provider::{Provider, ProviderConfig};

#[derive(Debug, Serialize)]
struct GeminiRequest {
    contents: Vec<GeminiContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system_instruction: Option<GeminiContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    generation_config: Option<GeminiGenerationConfig>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<GeminiTool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GeminiContent {
    #[serde(skip_serializing_if = "String::is_empty")]
    role: String,
    parts: Vec<GeminiPart>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GeminiPart {
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    function_call: Option<GeminiFunctionCall>,
    #[serde(skip_serializing_if = "Option::is_none")]
    function_response: Option<GeminiFunctionResponse>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GeminiFunctionCall {
    name: String,
    args: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GeminiFunctionResponse {
    name: String,
    response: serde_json::Value,
}

#[derive(Debug, Serialize)]
struct GeminiGenerationConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_output_tokens: Option<i32>,
}

#[derive(Debug, Serialize)]
struct GeminiTool {
    function_declarations: Vec<GeminiFunctionDeclaration>,
}

#[derive(Debug, Serialize)]
struct GeminiFunctionDeclaration {
    name: String,
    description: String,
    parameters: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct GeminiResponse {
    candidates: Vec<GeminiCandidate>,
    #[serde(default)]
    usage_metadata: Option<GeminiUsageMetadata>,
}

#[derive(Debug, Deserialize)]
struct GeminiCandidate {
    content: Option<GeminiContent>,
    #[serde(default)]
    finish_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GeminiUsageMetadata {
    #[serde(default)]
    prompt_token_count: Option<i32>,
    #[serde(default)]
    candidates_token_count: Option<i32>,
    #[serde(default)]
    total_token_count: Option<i32>,
}

pub struct GeminiProvider {
    name: String,
    http: Client,
    api_key: String,
    base_url: String,
}

impl GeminiProvider {
    pub fn new(name: &str, config: ProviderConfig) -> Result<Self> {
        let api_key = config.api_key.ok_or_else(|| AiError::ApiKeyMissing {
            provider: name.into(),
            env_var: "GEMINI_API_KEY".into(),
        })?;

        let base_url = config
            .base_url
            .unwrap_or_else(|| "https://generativelanguage.googleapis.com/v1beta".into());

        Ok(Self {
            name: name.into(),
            http: Client::builder()
                .timeout(std::time::Duration::from_secs(120))
                .build()
                .unwrap_or_else(|_| Client::new()),
            api_key,
            base_url,
        })
    }

    fn convert_messages(messages: &[ChatMessage]) -> (Vec<GeminiContent>, Option<GeminiContent>) {
        let mut contents = Vec::new();
        let mut system_instruction = None;

        for msg in messages {
            match msg.role.as_str() {
                "system" => {
                    system_instruction = Some(GeminiContent {
                        role: String::new(),
                        parts: vec![GeminiPart {
                            text: msg.content.clone(),
                            function_call: None,
                            function_response: None,
                        }],
                    });
                }
                "user" => {
                    contents.push(GeminiContent {
                        role: "user".into(),
                        parts: vec![GeminiPart {
                            text: msg.content.clone(),
                            function_call: None,
                            function_response: None,
                        }],
                    });
                }
                "assistant" => {
                    let mut parts = Vec::new();
                    if let Some(content) = &msg.content {
                        parts.push(GeminiPart {
                            text: Some(content.clone()),
                            function_call: None,
                            function_response: None,
                        });
                    }
                    if let Some(tool_calls) = &msg.tool_calls {
                        for tc in tool_calls {
                            parts.push(GeminiPart {
                                text: None,
                                function_call: Some(GeminiFunctionCall {
                                    name: tc.function.name.clone(),
                                    args: serde_json::from_str(&tc.function.arguments)
                                        .unwrap_or(serde_json::json!({})),
                                }),
                                function_response: None,
                            });
                        }
                    }
                    contents.push(GeminiContent {
                        role: "model".into(),
                        parts,
                    });
                }
                "tool" => {
                    if let Some(_call_id) = &msg.tool_call_id {
                        let name = msg.name.clone().unwrap_or_default();
                        contents.push(GeminiContent {
                            role: "function".into(),
                            parts: vec![GeminiPart {
                                text: None,
                                function_call: None,
                                function_response: Some(GeminiFunctionResponse {
                                    name,
                                    response: serde_json::json!({"result": msg.content}),
                                }),
                            }],
                        });
                    }
                }
                _ => {}
            }
        }

        (contents, system_instruction)
    }

    fn convert_tools(tools: &[Tool]) -> Vec<GeminiTool> {
        if tools.is_empty() {
            return vec![];
        }
        vec![GeminiTool {
            function_declarations: tools
                .iter()
                .filter(|t| t.tool_type == "function")
                .map(|t| GeminiFunctionDeclaration {
                    name: t.function.name.clone(),
                    description: t.function.description.clone(),
                    parameters: t.function.parameters.clone(),
                })
                .collect(),
        }]
    }

    fn normalize_response(resp: GeminiResponse) -> ChatCompletionResponse {
        let candidate = resp
            .candidates
            .into_iter()
            .next()
            .unwrap_or(GeminiCandidate {
                content: None,
                finish_reason: None,
            });

        let (text_content, tool_calls, has_tool_calls) = if let Some(content) = candidate.content {
            let mut text = String::new();
            let mut calls = Vec::new();
            for part in content.parts {
                if let Some(t) = part.text {
                    text.push_str(&t);
                }
                if let Some(fc) = part.function_call {
                    calls.push(ToolCall {
                        id: uuid::Uuid::new_v4().to_string(),
                        call_type: "function".into(),
                        function: Function {
                            name: fc.name,
                            arguments: serde_json::to_string(&fc.args).unwrap_or_default(),
                        },
                    });
                }
            }
            let has_tool_calls = !calls.is_empty();
            (
                if text.is_empty() { None } else { Some(text) },
                if has_tool_calls { Some(calls) } else { None },
                has_tool_calls,
            )
        } else {
            (None, None, false)
        };

        let finish_reason = if has_tool_calls {
            Some("tool_calls".into())
        } else {
            candidate.finish_reason.map(|r| {
                match r.as_str() {
                    "STOP" => "stop",
                    "MAX_TOKENS" => "length",
                    "SAFETY" => "content_filter",
                    "RECITATION" => "content_filter",
                    _ => &r,
                }
                .to_string()
            })
        };

        ChatCompletionResponse {
            id: uuid::Uuid::new_v4().to_string(),
            object: "chat.completion".into(),
            created: chrono::Utc::now().timestamp(),
            model: String::new(),
            choices: vec![Choice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".into(),
                    content: text_content,
                    tool_calls,
                    tool_call_id: None,
                    name: None,
                    refusal: None,
                },
                finish_reason,
            }],
            usage: resp.usage_metadata.map(|u| Usage {
                prompt_tokens: u.prompt_token_count,
                completion_tokens: u.candidates_token_count,
                total_tokens: u.total_token_count,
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
impl Provider for GeminiProvider {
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
        _extra: Option<serde_json::Value>,
    ) -> Result<ChatCompletionResponse> {
        let (contents, system_instruction) = Self::convert_messages(messages);
        let converted_tools = Self::convert_tools(tools);

        let req = GeminiRequest {
            contents,
            system_instruction,
            generation_config: Some(GeminiGenerationConfig {
                temperature,
                max_output_tokens: max_tokens,
            }),
            tools: converted_tools,
        };

        let url = format!(
            "{}/models/{}:generateContent?key={}",
            self.base_url.trim_end_matches('/'),
            model,
            self.api_key
        );

        let resp = self
            .http
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&req)
            .send()
            .await?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AiError::ProviderError {
                provider: self.name.clone(),
                message: format!("HTTP {status}: {body}"),
            });
        }

        let raw: GeminiResponse = resp.json().await?;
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
        let (contents, system_instruction) = Self::convert_messages(messages);
        let converted_tools = Self::convert_tools(tools);

        let req = GeminiRequest {
            contents,
            system_instruction,
            generation_config: Some(GeminiGenerationConfig {
                temperature,
                max_output_tokens: max_tokens,
            }),
            tools: converted_tools,
        };

        let url = format!(
            "{}/models/{}:streamGenerateContent?alt=sse&key={}",
            self.base_url.trim_end_matches('/'),
            model,
            self.api_key
        );

        let resp = self
            .http
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&req)
            .send()
            .await?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AiError::ProviderError {
                provider: self.name.clone(),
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
                                if let Ok(resp) = serde_json::from_str::<GeminiResponse>(data) {
                                    let normalized = Self::normalize_response(resp);
                                    for choice in normalized.choices {
                                        chunks.push(Ok(ChatCompletionChunk {
                                            id: normalized.id.clone(),
                                            object: "chat.completion.chunk".into(),
                                            created: normalized.created,
                                            model: normalized.model.clone(),
                                            choices: vec![StreamChoice {
                                                index: choice.index,
                                                delta: Delta {
                                                    role: Some(choice.message.role),
                                                    content: choice.message.content,
                                                    tool_calls: choice.message.tool_calls,
                                                },
                                                finish_reason: choice.finish_reason,
                                            }],
                                        }));
                                    }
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
