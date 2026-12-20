use async_trait::async_trait;
use futures::stream::BoxStream;
use std::collections::HashMap;

use crate::error::Result;
use crate::message::{
    ChatCompletionChunk, ChatCompletionResponse, ChatMessage, StreamingTranscriptionChunk, Tool,
    TranscriptionResult,
};

#[derive(Debug, Clone, Default)]
pub struct ProviderConfig {
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub org_id: Option<String>,
    pub project_id: Option<String>,
    pub region: Option<String>,
    pub aws_access_key: Option<String>,
    pub aws_secret_key: Option<String>,
    pub aws_session_token: Option<String>,
    pub extra_headers: HashMap<String, String>,
    pub extra_body: Option<serde_json::Value>,
}

#[async_trait]
pub trait Provider: Send + Sync {
    fn name(&self) -> &str;

    async fn chat_completions_create(
        &self,
        model: &str,
        messages: &[ChatMessage],
        tools: &[Tool],
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<ChatCompletionResponse>;

    async fn achat_completions_create(
        &self,
        model: &str,
        messages: &[ChatMessage],
        tools: &[Tool],
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<ChatCompletionResponse>;

    async fn chat_completions_create_stream(
        &self,
        model: &str,
        messages: &[ChatMessage],
        tools: &[Tool],
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<BoxStream<'static, Result<ChatCompletionChunk>>>;

    async fn achat_completions_create_stream(
        &self,
        model: &str,
        messages: &[ChatMessage],
        tools: &[Tool],
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<BoxStream<'static, Result<ChatCompletionChunk>>>;
}

#[async_trait]
pub trait AudioProvider: Send + Sync {
    fn name(&self) -> &str;

    async fn transcriptions_create(
        &self,
        model: &str,
        audio_data: Vec<u8>,
        filename: Option<&str>,
        language: Option<&str>,
        prompt: Option<&str>,
        temperature: Option<f64>,
        extra: Option<serde_json::Value>,
    ) -> Result<TranscriptionResult>;

    async fn transcriptions_create_stream(
        &self,
        model: &str,
        audio_data: Vec<u8>,
        filename: Option<&str>,
        language: Option<&str>,
        prompt: Option<&str>,
        temperature: Option<f64>,
        extra: Option<serde_json::Value>,
    ) -> Result<BoxStream<'static, Result<StreamingTranscriptionChunk>>>;
}

pub struct ProviderFactory;

impl ProviderFactory {
    pub fn create_provider(
        provider_key: &str,
        config: ProviderConfig,
    ) -> Result<Box<dyn Provider>> {
        let providers = crate::providers::PROVIDER_ENV_MAP;
        let supported: Vec<&str> = providers.iter().map(|(k, _)| *k).collect();

        if !supported.contains(&provider_key) {
            return Err(crate::error::AiError::ProviderNotFound {
                provider: provider_key.into(),
                available: supported.join(", "),
            });
        }

        crate::providers::create_provider(provider_key, config)
    }

    pub fn get_supported_providers() -> Vec<&'static str> {
        crate::providers::PROVIDER_ENV_MAP
            .iter()
            .map(|(k, _)| *k)
            .collect()
    }
}
