use async_trait::async_trait;
use futures::stream::BoxStream;
use std::collections::HashMap;

use crate::error::Result;
use crate::message::{
    ChatCompletionChunk, ChatCompletionResponse, ChatMessage, ImageResult,
    StreamingTranscriptionChunk, Tool, TranscriptionResult, VideoResult,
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

#[async_trait]
pub trait TTSProvider: Send + Sync {
    fn name(&self) -> &str;

    /// 语音合成（文本 → 音频），返回音频数据或 URL
    async fn tts_create(
        &self,
        model: &str,
        text: &str,
        voice: Option<&str>,
        format: Option<&str>,
        extra: Option<serde_json::Value>,
    ) -> Result<crate::providers::bailian_voice::TTSResult>;
}

#[async_trait]
pub trait VideoProvider: Send + Sync {
    fn name(&self) -> &str;

    /// 提交视频生成任务（异步：返回 video_id，后续轮询 videos_get）
    async fn videos_create(
        &self,
        model: &str,
        prompt: &str,
        mode: Option<&str>,
        duration: Option<&str>,
        size: Option<&str>,
        extra: Option<serde_json::Value>,
    ) -> Result<VideoResult>;

    /// 轮询视频任务状态（succeeded 时 url 可用）
    async fn videos_get(
        &self,
        video_id: &str,
        extra: Option<serde_json::Value>,
    ) -> Result<VideoResult>;
}

#[async_trait]
pub trait ImageProvider: Send + Sync {
    fn name(&self) -> &str;

    /// 生成图像（同步：返回 url 或 b64_json）
    async fn images_generations_create(
        &self,
        model: &str,
        prompt: &str,
        size: Option<&str>,
        n: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<ImageResult>;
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
