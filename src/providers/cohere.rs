use async_trait::async_trait;
use futures::stream::BoxStream;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::error::{AiError, Result};
use crate::message::*;
use crate::provider::{Provider, ProviderConfig};

#[derive(Debug, Serialize)]
struct CohereRequest {
    model: String,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    chat_history: Option<Vec<CohereChatMessage>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<i32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<CohereTool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize)]
struct CohereChatMessage {
    role: String,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<CohereToolCall>>,
}

#[derive(Debug, Serialize)]
struct CohereTool {
    name: String,
    description: String,
    parameter_definitions: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
struct CohereToolCall {
    name: String,
    parameters: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct CohereResponse {
    text: String,
    #[serde(default)]
    generation_id: Option<String>,
    #[serde(default)]
    finish_reason: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<CohereToolCall>>,
    #[serde(default)]
    meta: Option<CohereMeta>,
}

#[derive(Debug, Deserialize)]
struct CohereMeta {
    #[serde(default)]
    billed_units: Option<CohereBilledUnits>,
}

#[derive(Debug, Deserialize)]
struct CohereBilledUnits {
    #[serde(default)]
    input_tokens: Option<i32>,
    #[serde(default)]
    output_tokens: Option<i32>,
}

pub struct CohereProvider {
    http: Client,
    api_key: String,
    base_url: String,
}

impl CohereProvider {
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key = config.api_key.ok_or_else(|| AiError::ApiKeyMissing {
            provider: "cohere".into(),
            env_var: "COHERE_API_KEY".into(),
        })?;

        let base_url = config
            .base_url
            .unwrap_or_else(|| "https://api.cohere.ai/v1".into());

        Ok(Self {
            http: Client::builder()
                .timeout(std::time::Duration::from_secs(120))
                .build()
                .unwrap_or_else(|_| Client::new()),
            api_key,
            base_url,
        })
    }

    fn convert_messages(messages: &[ChatMessage]) -> (String, Vec<CohereChatMessage>) {
        let mut chat_history = Vec::new();
        let mut message = String::new();

        for msg in messages {
            match msg.role.as_str() {
                "user" => {
                    if message.is_empty() {
                        message = msg.content.clone().unwrap_or_default();
                    } else {
                        chat_history.push(CohereChatMessage {
                            role: "USER".into(),
                            message: msg.content.clone().unwrap_or_default(),
                            tool_calls: None,
                        });
                    }
                }
                "assistant" => {
                    let tool_calls = msg.tool_calls.as_ref().map(|calls| {
                        calls
                            .iter()
                            .map(|tc| CohereToolCall {
                                name: tc.function.name.clone(),
                                parameters: serde_json::from_str(&tc.function.arguments)
                                    .unwrap_or(serde_json::json!({})),
                            })
                            .collect()
                    });
                    chat_history.push(CohereChatMessage {
                        role: "CHATBOT".into(),
                        message: msg.content.clone().unwrap_or_default(),
                        tool_calls,
                    });
                }
                "system" => {
                    chat_history.push(CohereChatMessage {
                        role: "SYSTEM".into(),
                        message: msg.content.clone().unwrap_or_default(),
                        tool_calls: None,
                    });
                }
                "tool" => {
                    chat_history.push(CohereChatMessage {
                        role: "USER".into(),
                        message: format!(
                            "Tool result: {}",
                            msg.content.clone().unwrap_or_default()
                        ),
                        tool_calls: None,
                    });
                }
                _ => {}
            }
        }

        (message, chat_history)
    }

    fn convert_tools(tools: &[Tool]) -> Vec<CohereTool> {
        tools
            .iter()
            .filter(|t| t.tool_type == "function")
            .map(|t| CohereTool {
                name: t.function.name.clone(),
                description: t.function.description.clone(),
                parameter_definitions: Some(t.function.parameters.clone()),
            })
            .collect()
    }

    fn normalize_response(resp: CohereResponse) -> ChatCompletionResponse {
        let tool_calls = resp.tool_calls.map(|calls| {
            calls
                .into_iter()
                .map(|tc| ToolCall {
                    id: uuid::Uuid::new_v4().to_string(),
                    call_type: "function".into(),
                    function: Function {
                        name: tc.name,
                        arguments: serde_json::to_string(&tc.parameters).unwrap_or_default(),
                    },
                })
                .collect()
        });

        let mut usage = None;
        if let Some(meta) = resp.meta {
            if let Some(units) = meta.billed_units {
                usage = Some(Usage {
                    prompt_tokens: units.input_tokens,
                    completion_tokens: units.output_tokens,
                    total_tokens: units
                        .input_tokens
                        .zip(units.output_tokens)
                        .map(|(i, o)| i + o),
                    completion_tokens_details: None,
                    prompt_tokens_details: None,
                });
            }
        }

        ChatCompletionResponse {
            id: resp
                .generation_id
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            object: "chat.completion".into(),
            created: chrono::Utc::now().timestamp(),
            model: String::new(),
            choices: vec![Choice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".into(),
                    content: Some(resp.text),
                    tool_calls,
                    tool_call_id: None,
                    name: None,
                    refusal: None,
                },
                finish_reason: resp.finish_reason,
            }],
            usage,
            intermediate_responses: None,
            tool_policy_events: None,
            tool_events: None,
        }
    }
}

#[async_trait]
impl Provider for CohereProvider {
    fn name(&self) -> &str {
        "cohere"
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
        let (message, chat_history) = Self::convert_messages(messages);
        let converted_tools = Self::convert_tools(tools);

        let req = CohereRequest {
            model: model.into(),
            message,
            chat_history: if chat_history.is_empty() {
                None
            } else {
                Some(chat_history)
            },
            temperature,
            max_tokens,
            tools: converted_tools,
            stream: None,
        };

        let url = format!("{}/chat", self.base_url.trim_end_matches('/'));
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
                provider: "cohere".into(),
                message: format!("HTTP {status}: {body}"),
            });
        }

        let raw: CohereResponse = resp.json().await?;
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
        _model: &str,
        _messages: &[ChatMessage],
        _tools: &[Tool],
        _temperature: Option<f64>,
        _max_tokens: Option<i32>,
        _extra: Option<serde_json::Value>,
    ) -> Result<BoxStream<'static, Result<ChatCompletionChunk>>> {
        Err(AiError::Stream(
            "Cohere streaming not yet implemented".into(),
        ))
    }

    async fn achat_completions_create_stream(
        &self,
        _model: &str,
        _messages: &[ChatMessage],
        _tools: &[Tool],
        _temperature: Option<f64>,
        _max_tokens: Option<i32>,
        _extra: Option<serde_json::Value>,
    ) -> Result<BoxStream<'static, Result<ChatCompletionChunk>>> {
        Err(AiError::Stream(
            "Cohere streaming not yet implemented".into(),
        ))
    }
}
