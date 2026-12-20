use async_trait::async_trait;
use futures::stream::BoxStream;
use reqwest::Client;

use crate::error::{AiError, Result};
use crate::message::*;
use crate::provider::{Provider, ProviderConfig};

pub struct GoogleProvider {
    _http: Client,
    api_key: String,
}

impl GoogleProvider {
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key = config.api_key.ok_or_else(|| AiError::ApiKeyMissing {
            provider: "google".into(),
            env_var: "GOOGLE_API_KEY".into(),
        })?;

        Ok(Self {
            _http: Client::new(),
            api_key,
        })
    }
}

#[async_trait]
impl Provider for GoogleProvider {
    fn name(&self) -> &str {
        "google"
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
        // Google provider delegates to Gemini under the hood
        let gemini_config = ProviderConfig {
            api_key: Some(self.api_key.clone()),
            ..Default::default()
        };
        let gemini = super::gemini::GeminiProvider::new("google", gemini_config)?;
        gemini
            .chat_completions_create(model, messages, tools, temperature, max_tokens, extra)
            .await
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
        let gemini_config = ProviderConfig {
            api_key: Some(self.api_key.clone()),
            ..Default::default()
        };
        let gemini = super::gemini::GeminiProvider::new("google", gemini_config)?;
        gemini
            .chat_completions_create_stream(model, messages, tools, temperature, max_tokens, extra)
            .await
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
