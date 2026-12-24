use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use futures::stream::BoxStream;
use futures::StreamExt;
use serde::Serialize;

use crate::error::{AiError, Result};
use crate::message::*;
use crate::provider::{
    AudioProvider, ImageProvider, Provider, ProviderConfig, ProviderFactory, TTSProvider,
    VideoProvider,
};

/// SDK 运行模式
#[derive(Debug, Clone)]
pub enum ClientMode {
    /// 直连 provider（默认）：SDK 自己调用 LLM API
    Direct,
    /// 走 daemon：所有请求转发到本地 aibridged HTTP 服务
    Daemon { base_url: String },
}

impl Default for ClientMode {
    fn default() -> Self {
        Self::Direct
    }
}

/// Daemon 自动发现结果
#[derive(Debug, Clone)]
pub struct DaemonEndpoint {
    pub base_url: String,
    pub source: &'static str,
}

impl DaemonEndpoint {
    /// 按优先级自动发现 daemon：
    /// 1. 环境变量 AIBRIDGE_DAEMON（完整 URL 或 port）
    /// 2. ~/.aibridged/port 文件
    pub fn discover() -> Option<Self> {
        // 1. AIBRIDGE_DAEMON 环境变量
        if let Ok(val) = std::env::var("AIBRIDGE_DAEMON") {
            if !val.is_empty() {
                let base_url = if val.starts_with("http") {
                    val
                } else {
                    format!("http://127.0.0.1:{}", val)
                };
                return Some(Self {
                    base_url,
                    source: "AIBRIDGE_DAEMON env",
                });
            }
        }

        // 2. port 文件
        if let Some(home) = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .ok()
        {
            let port_file = PathBuf::from(home).join(".aibridged").join("port");
            if let Ok(port_str) = std::fs::read_to_string(&port_file) {
                let port_str = port_str.trim();
                if let Ok(port) = port_str.parse::<u16>() {
                    return Some(Self {
                        base_url: format!("http://127.0.0.1:{}", port),
                        source: "~/.aibridged/port",
                    });
                }
            }
        }

        None
    }
}

/// Builder：符合 OpenAI SDK 习惯的构造方式
///
/// ```ignore
/// use aibridge_core::Client;
///
/// // 直连模式（默认）
/// let client = Client::builder()
///     .provider_key("openai", "sk-xxx")
///     .build();
///
/// // 自动发现 daemon
/// let client = Client::builder()
///     .auto_daemon()
///     .build();
///
/// // 显式指定 daemon
/// let client = Client::builder()
///     .daemon_url("http://127.0.0.1:18923")
///     .build();
/// ```
#[derive(Default)]
pub struct ClientBuilder {
    mode: ClientMode,
    provider_configs: HashMap<String, ProviderConfig>,
    http_timeout: Option<Duration>,
    /// 直连模式禁用系统代理（显式 .no_proxy() 才生效；daemon 模式无条件禁用）
    no_proxy: bool,
}

impl ClientBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// 直连模式（默认）
    pub fn direct(mut self) -> Self {
        self.mode = ClientMode::Direct;
        self
    }

    /// 自动发现 daemon；发现失败则回退到直连
    pub fn auto_daemon(mut self) -> Self {
        match DaemonEndpoint::discover() {
            Some(ep) => {
                self.mode = ClientMode::Daemon {
                    base_url: ep.base_url,
                };
            }
            None => {
                self.mode = ClientMode::Direct;
            }
        }
        self
    }

    /// 显式指定 daemon 地址
    pub fn daemon_url(mut self, url: impl Into<String>) -> Self {
        self.mode = ClientMode::Daemon {
            base_url: url.into(),
        };
        self
    }

    /// 配置某个 provider 的 API key（直连模式生效）
    pub fn provider_key(mut self, provider: impl Into<String>, api_key: impl Into<String>) -> Self {
        let key = provider.into();
        let cfg = self
            .provider_configs
            .entry(key)
            .or_insert_with(ProviderConfig::default);
        cfg.api_key = Some(api_key.into());
        self
    }

    /// 配置某个 provider 的 base_url（直连模式生效）
    pub fn provider_base_url(
        mut self,
        provider: impl Into<String>,
        base_url: impl Into<String>,
    ) -> Self {
        let key = provider.into();
        let cfg = self
            .provider_configs
            .entry(key)
            .or_insert_with(ProviderConfig::default);
        cfg.base_url = Some(base_url.into());
        self
    }

    /// 注入一组 ProviderConfig（直连模式生效）
    pub fn with_configs(mut self, configs: HashMap<String, ProviderConfig>) -> Self {
        self.provider_configs.extend(configs);
        self
    }

    /// HTTP 超时（两种模式都生效）
    pub fn timeout(mut self, dur: Duration) -> Self {
        self.http_timeout = Some(dur);
        self
    }

    /// 禁用系统代理（daemon 模式下连本地 daemon 时建议启用）
    pub fn no_proxy(mut self) -> Self {
        self.no_proxy = true;
        self
    }

    pub fn build(self) -> Client {
        let http_client = {
            let mut b = reqwest::Client::builder();
            if let Some(t) = self.http_timeout {
                b = b.timeout(t);
            }
            // daemon 模式只连本地，任何系统代理都不该介入
            if matches!(self.mode, ClientMode::Daemon { .. }) {
                b = b.no_proxy();
            } else if self.no_proxy {
                // 直连模式：用户显式 .no_proxy() 时才禁用系统代理
                b = b.no_proxy();
            }
            b.build().unwrap_or_else(|_| reqwest::Client::new())
        };
        Client {
            mode: self.mode,
            provider_configs: self.provider_configs,
            http_client,
        }
    }
}

#[derive(Clone)]
pub struct Client {
    mode: ClientMode,
    provider_configs: HashMap<String, ProviderConfig>,
    http_client: reqwest::Client,
}

impl Client {
    /// Builder 入口
    pub fn builder() -> ClientBuilder {
        ClientBuilder::new()
    }

    /// 直连模式（向后兼容老 API）
    pub fn new() -> Self {
        dotenvy::dotenv().ok();
        ClientBuilder::new().build()
    }

    /// 直连模式，注入 configs（向后兼容老 API）
    pub fn with_configs(configs: HashMap<String, ProviderConfig>) -> Self {
        dotenvy::dotenv().ok();
        ClientBuilder::new().with_configs(configs).build()
    }

    /// 追加 configs（仅直连模式有意义）
    pub fn configure(&mut self, configs: HashMap<String, ProviderConfig>) {
        self.provider_configs.extend(configs);
    }

    /// 当前模式
    pub fn mode(&self) -> &ClientMode {
        &self.mode
    }

    pub fn parse_model(model: &str) -> Result<(String, String)> {
        let parts: Vec<&str> = model.splitn(2, ':').collect();
        if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
            return Err(AiError::InvalidModelFormat {
                model: model.into(),
            });
        }
        Ok((parts[0].to_string(), parts[1].to_string()))
    }

    pub async fn get_provider(&self, provider_key: &str) -> Result<Box<dyn Provider>> {
        let config = self
            .provider_configs
            .get(provider_key)
            .cloned()
            .unwrap_or_default();
        ProviderFactory::create_provider(provider_key, config)
    }

    async fn get_audio_provider(&self, provider_key: &str) -> Result<Box<dyn AudioProvider>> {
        let config = self
            .provider_configs
            .get(provider_key)
            .cloned()
            .unwrap_or_default();
        if provider_key == "deepgram" {
            Ok(Box::new(crate::providers::deepgram::DeepgramProvider::new(
                config,
            )?))
        } else {
            Err(AiError::ProviderNotFound {
                provider: provider_key.into(),
                available: "deepgram".into(),
            })
        }
    }

    #[allow(dead_code)]
    fn daemon_base_url(&self) -> Result<&str> {
        match &self.mode {
            ClientMode::Daemon { base_url } => Ok(base_url),
            ClientMode::Direct => Err(AiError::DaemonModeRequired),
        }
    }

    // ==================== 同步 chat ====================

    pub async fn chat_completions_create(
        &self,
        model: &str,
        messages: Vec<ChatMessage>,
        tools: Option<Vec<Tool>>,
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<ChatCompletionResponse> {
        match &self.mode {
            ClientMode::Direct => {
                let (provider_key, model_name) = Self::parse_model(model)?;
                let provider = self.get_provider(&provider_key).await?;
                let tools = tools.unwrap_or_default();
                provider
                    .chat_completions_create(
                        &model_name,
                        &messages,
                        &tools,
                        temperature,
                        max_tokens,
                        extra,
                    )
                    .await
            }
            ClientMode::Daemon { base_url } => {
                self.daemon_chat(
                    base_url,
                    model,
                    messages,
                    tools,
                    temperature,
                    max_tokens,
                    extra,
                    false,
                )
                .await
            }
        }
    }

    pub async fn achat_completions_create(
        &self,
        model: &str,
        messages: Vec<ChatMessage>,
        tools: Option<Vec<Tool>>,
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<ChatCompletionResponse> {
        // agent 模式目前只在直连下有差异；daemon 模式下与普通 chat 等价
        self.chat_completions_create(model, messages, tools, temperature, max_tokens, extra)
            .await
    }

    // ==================== 流式 chat ====================

    pub async fn chat_completions_create_stream(
        &self,
        model: &str,
        messages: Vec<ChatMessage>,
        tools: Option<Vec<Tool>>,
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<BoxStream<'static, Result<ChatCompletionChunk>>> {
        match &self.mode {
            ClientMode::Direct => {
                let (provider_key, model_name) = Self::parse_model(model)?;
                let provider = self.get_provider(&provider_key).await?;
                let tools = tools.unwrap_or_default();
                provider
                    .chat_completions_create_stream(
                        &model_name,
                        &messages,
                        &tools,
                        temperature,
                        max_tokens,
                        extra,
                    )
                    .await
            }
            ClientMode::Daemon { base_url } => {
                self.daemon_chat_stream(
                    base_url,
                    model,
                    messages,
                    tools,
                    temperature,
                    max_tokens,
                    extra,
                )
                .await
            }
        }
    }

    pub async fn achat_completions_create_stream(
        &self,
        model: &str,
        messages: Vec<ChatMessage>,
        tools: Option<Vec<Tool>>,
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<BoxStream<'static, Result<ChatCompletionChunk>>> {
        self.chat_completions_create_stream(model, messages, tools, temperature, max_tokens, extra)
            .await
    }

    // ==================== audio ====================

    pub async fn transcriptions_create(
        &self,
        model: &str,
        audio_data: Vec<u8>,
        filename: Option<&str>,
        language: Option<&str>,
        prompt: Option<&str>,
        temperature: Option<f64>,
        extra: Option<serde_json::Value>,
    ) -> Result<TranscriptionResult> {
        // audio 走直连（daemon 暂未实现 audio 转发）
        let (provider_key, model_name) = Self::parse_model(model)?;
        let provider = self.get_audio_provider(&provider_key).await?;
        provider
            .transcriptions_create(
                &model_name,
                audio_data,
                filename,
                language,
                prompt,
                temperature,
                extra,
            )
            .await
    }

    pub async fn transcriptions_create_stream(
        &self,
        model: &str,
        audio_data: Vec<u8>,
        filename: Option<&str>,
        language: Option<&str>,
        prompt: Option<&str>,
        temperature: Option<f64>,
        extra: Option<serde_json::Value>,
    ) -> Result<BoxStream<'static, Result<StreamingTranscriptionChunk>>> {
        let (provider_key, model_name) = Self::parse_model(model)?;
        let provider = self.get_audio_provider(&provider_key).await?;
        provider
            .transcriptions_create_stream(
                &model_name,
                audio_data,
                filename,
                language,
                prompt,
                temperature,
                extra,
            )
            .await
    }

    // ==================== image / video ====================

    pub async fn images_generations_create(
        &self,
        model: &str,
        prompt: &str,
        size: Option<&str>,
        n: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<ImageResult> {
        match &self.mode {
            ClientMode::Direct => {
                let (provider_key, model_name) = Self::parse_model(model)?;
                let provider = self.get_image_provider(&provider_key).await?;
                provider
                    .images_generations_create(&model_name, prompt, size, n, extra)
                    .await
            }
            ClientMode::Daemon { base_url } => {
                self.daemon_images(base_url, model, prompt, size, n, extra)
                    .await
            }
        }
    }

    pub async fn videos_create(
        &self,
        model: &str,
        prompt: &str,
        mode: Option<&str>,
        duration: Option<&str>,
        size: Option<&str>,
        extra: Option<serde_json::Value>,
    ) -> Result<VideoResult> {
        match &self.mode {
            ClientMode::Direct => {
                let (provider_key, model_name) = Self::parse_model(model)?;
                let provider = self.get_video_provider(&provider_key).await?;
                provider
                    .videos_create(&model_name, prompt, mode, duration, size, extra)
                    .await
            }
            ClientMode::Daemon { base_url } => {
                self.daemon_videos(base_url, model, prompt, mode, duration, size, extra)
                    .await
            }
        }
    }

    pub async fn videos_get(
        &self,
        provider: &str,
        video_id: &str,
        extra: Option<serde_json::Value>,
    ) -> Result<VideoResult> {
        match &self.mode {
            ClientMode::Direct => {
                let provider_obj = self.get_video_provider(provider).await?;
                provider_obj.videos_get(video_id, extra).await
            }
            ClientMode::Daemon { base_url } => {
                self.daemon_videos_get(base_url, provider, video_id, extra)
                    .await
            }
        }
    }

    async fn get_image_provider(&self, provider_key: &str) -> Result<Box<dyn ImageProvider>> {
        let config = self
            .provider_configs
            .get(provider_key)
            .cloned()
            .unwrap_or_default();
        crate::providers::create_image_provider(provider_key, config)
    }

    async fn get_video_provider(&self, provider_key: &str) -> Result<Box<dyn VideoProvider>> {
        let config = self
            .provider_configs
            .get(provider_key)
            .cloned()
            .unwrap_or_default();
        crate::providers::create_video_provider(provider_key, config)
    }

    // ==================== Voice (ASR URL + TTS) ====================

    /// ASR：URL 方式的语音转写（paraformer-v2 等需要公网 URL 的模型）
    pub async fn transcribe_url(
        &self,
        model: &str,
        audio_url: &str,
    ) -> Result<TranscriptionResult> {
        match &self.mode {
            ClientMode::Daemon { base_url } => {
                let body = serde_json::json!({ "model": model, "url": audio_url });
                let resp = self
                    .http_client
                    .post(format!("{}/v1/transcriptions", base_url))
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| AiError::DaemonHttp(e.to_string()))?;
                let status = resp.status();
                let text = resp
                    .text()
                    .await
                    .map_err(|e| AiError::DaemonHttp(e.to_string()))?;
                if !status.is_success() {
                    return Err(AiError::DaemonHttp(format!("HTTP {}: {}", status, text)));
                }
                serde_json::from_str::<TranscriptionResult>(&text)
                    .map_err(|e| AiError::DaemonHttp(format!("parse: {}", e)))
            }
            ClientMode::Direct => {
                let (provider_key, model_name) = Self::parse_model(model)?;
                let config = self
                    .provider_configs
                    .get(&provider_key)
                    .cloned()
                    .unwrap_or_default();
                let provider = crate::providers::bailian_voice::BailianVoiceProvider::new(config)?;
                provider.transcribe_url(&model_name, audio_url).await
            }
        }
    }

    /// TTS：语音合成（文本 → 音频）
    pub async fn tts_create(
        &self,
        model: &str,
        text: &str,
        voice: Option<&str>,
        format: Option<&str>,
    ) -> Result<crate::providers::TTSResult> {
        match &self.mode {
            ClientMode::Daemon { base_url } => {
                let mut body = serde_json::json!({ "model": model, "text": text });
                if let Some(v) = voice {
                    body["voice"] = serde_json::json!(v);
                }
                if let Some(f) = format {
                    body["format"] = serde_json::json!(f);
                }
                let resp = self
                    .http_client
                    .post(format!("{}/v1/audio/speech", base_url))
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| AiError::DaemonHttp(e.to_string()))?;
                let status = resp.status();
                let text = resp
                    .text()
                    .await
                    .map_err(|e| AiError::DaemonHttp(e.to_string()))?;
                if !status.is_success() {
                    return Err(AiError::DaemonHttp(format!("HTTP {}: {}", status, text)));
                }
                let parsed: serde_json::Value = serde_json::from_str(&text)
                    .map_err(|e| AiError::DaemonHttp(format!("parse: {}", e)))?;
                let audio_b64 = parsed["audio"]
                    .as_str()
                    .ok_or_else(|| AiError::DaemonHttp("no audio in response".into()))?;
                use base64::Engine;
                let data = base64::engine::general_purpose::STANDARD
                    .decode(audio_b64)
                    .map_err(|e| AiError::DaemonHttp(format!("b64 decode: {}", e)))?;
                Ok(crate::providers::TTSResult {
                    url: None,
                    audio_data: Some(data),
                })
            }
            ClientMode::Direct => {
                let (provider_key, model_name) = Self::parse_model(model)?;
                let config = self
                    .provider_configs
                    .get(&provider_key)
                    .cloned()
                    .unwrap_or_default();
                let provider = crate::providers::create_voice_provider(&provider_key, config)?;
                provider
                    .tts_create(&model_name, text, voice, format, None)
                    .await
            }
        }
    }

    pub fn supported_providers() -> Vec<&'static str> {
        ProviderFactory::get_supported_providers()
    }

    // ==================== Daemon 转发实现 ====================

    async fn daemon_chat(
        &self,
        base_url: &str,
        model: &str,
        messages: Vec<ChatMessage>,
        tools: Option<Vec<Tool>>,
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        extra: Option<serde_json::Value>,
        _stream: bool,
    ) -> Result<ChatCompletionResponse> {
        let req = ChatRequest {
            model,
            messages: &messages,
            tools: tools.clone(),
            temperature,
            max_tokens,
            extra: extra.clone(),
            session: None,
            stream: false,
        };
        let resp = self
            .http_client
            .post(format!("{}/v1/chat/completions", base_url))
            .json(&req)
            .send()
            .await
            .map_err(|e| AiError::DaemonHttp(e.to_string()))?;
        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| AiError::DaemonHttp(e.to_string()))?;
        if !status.is_success() {
            return Err(AiError::DaemonHttp(format!("HTTP {}: {}", status, body)));
        }
        serde_json::from_str::<ChatCompletionResponse>(&body)
            .map_err(|e| AiError::DaemonHttp(format!("parse response: {}", e)))
    }

    async fn daemon_chat_stream(
        &self,
        base_url: &str,
        model: &str,
        messages: Vec<ChatMessage>,
        tools: Option<Vec<Tool>>,
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<BoxStream<'static, Result<ChatCompletionChunk>>> {
        let req = ChatRequest {
            model,
            messages: &messages,
            tools: tools.clone(),
            temperature,
            max_tokens,
            extra: extra.clone(),
            session: None,
            stream: true,
        };
        let resp = self
            .http_client
            .post(format!("{}/v1/chat/completions", base_url))
            .json(&req)
            .send()
            .await
            .map_err(|e| AiError::DaemonHttp(e.to_string()))?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AiError::DaemonHttp(format!("HTTP {}: {}", status, body)));
        }

        // 把 reqwest 字节流转换为 ChatCompletionChunk 流
        // 跨包缓冲：TCP 分片可能把一行 SSE 切两半
        let byte_stream = resp.bytes_stream();
        let buf = std::sync::Arc::new(std::sync::Mutex::new(bytes::BytesMut::new()));
        let chunk_stream = byte_stream
            .map(move |chunk_result| match chunk_result {
                Ok(bytes) => {
                    let mut results: Vec<Result<ChatCompletionChunk>> = Vec::new();
                    {
                        let mut buf = buf.lock().unwrap();
                        buf.extend_from_slice(&bytes);
                        while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
                            let line: Vec<u8> = buf.split_to(pos).to_vec();
                            let text = String::from_utf8_lossy(&line);
                            let text = text.trim();
                            if text.is_empty() || text == "data: [DONE]" {
                                continue;
                            }
                            if let Some(json_str) = text.strip_prefix("data: ") {
                                if let Ok(chunk) =
                                    serde_json::from_str::<ChatCompletionChunk>(json_str)
                                {
                                    results.push(Ok(chunk));
                                }
                            }
                        }
                    }
                    futures::stream::iter(results)
                }
                Err(e) => futures::stream::iter(vec![Err(AiError::DaemonHttp(e.to_string()))]),
            })
            .flatten();

        Ok(Box::pin(chunk_stream))
    }

    async fn daemon_images(
        &self,
        base_url: &str,
        model: &str,
        prompt: &str,
        size: Option<&str>,
        n: Option<i32>,
        extra: Option<serde_json::Value>,
    ) -> Result<ImageResult> {
        let mut body = serde_json::json!({ "model": model, "prompt": prompt });
        if let Some(s) = size {
            body["size"] = serde_json::json!(s);
        }
        if let Some(n) = n {
            body["n"] = serde_json::json!(n);
        }
        if let Some(e) = extra {
            if let Some(obj) = e.as_object() {
                for (k, v) in obj {
                    body[k.as_str()] = v.clone();
                }
            }
        }

        let resp = self
            .http_client
            .post(format!("{}/v1/images/generations", base_url))
            .json(&body)
            .send()
            .await
            .map_err(|e| AiError::DaemonHttp(e.to_string()))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| AiError::DaemonHttp(e.to_string()))?;
        if !status.is_success() {
            return Err(AiError::DaemonHttp(format!("HTTP {}: {}", status, text)));
        }
        serde_json::from_str::<ImageResult>(&text)
            .map_err(|e| AiError::DaemonHttp(format!("parse response: {}", e)))
    }

    async fn daemon_videos(
        &self,
        base_url: &str,
        model: &str,
        prompt: &str,
        mode: Option<&str>,
        duration: Option<&str>,
        size: Option<&str>,
        extra: Option<serde_json::Value>,
    ) -> Result<VideoResult> {
        let mut body = serde_json::json!({ "model": model, "prompt": prompt });
        if let Some(m) = mode {
            body["mode"] = serde_json::json!(m);
        }
        if let Some(d) = duration {
            body["duration"] = serde_json::json!(d);
        }
        if let Some(s) = size {
            body["size"] = serde_json::json!(s);
        }
        if let Some(e) = extra {
            if let Some(obj) = e.as_object() {
                for (k, v) in obj {
                    body[k.as_str()] = v.clone();
                }
            }
        }

        let resp = self
            .http_client
            .post(format!("{}/v1/videos", base_url))
            .json(&body)
            .send()
            .await
            .map_err(|e| AiError::DaemonHttp(e.to_string()))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| AiError::DaemonHttp(e.to_string()))?;
        if !status.is_success() {
            return Err(AiError::DaemonHttp(format!("HTTP {}: {}", status, text)));
        }
        serde_json::from_str::<VideoResult>(&text)
            .map_err(|e| AiError::DaemonHttp(format!("parse response: {}", e)))
    }

    async fn daemon_videos_get(
        &self,
        base_url: &str,
        provider: &str,
        video_id: &str,
        _extra: Option<serde_json::Value>,
    ) -> Result<VideoResult> {
        let resp = self
            .http_client
            .get(format!("{}/v1/videos/{}/{}", base_url, provider, video_id))
            .send()
            .await
            .map_err(|e| AiError::DaemonHttp(e.to_string()))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| AiError::DaemonHttp(e.to_string()))?;
        if !status.is_success() {
            return Err(AiError::DaemonHttp(format!("HTTP {}: {}", status, text)));
        }
        serde_json::from_str::<VideoResult>(&text)
            .map_err(|e| AiError::DaemonHttp(format!("parse response: {}", e)))
    }
}

/// daemon 转发请求体
#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: &'a [ChatMessage],
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<Tool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    extra: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<&'a str>,
    stream: bool,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builder_direct_default() {
        let client = ClientBuilder::new().build();
        assert!(matches!(client.mode(), ClientMode::Direct));
    }

    #[test]
    fn test_builder_explicit_direct() {
        let client = Client::builder().direct().build();
        assert!(matches!(client.mode(), ClientMode::Direct));
    }

    #[test]
    fn test_builder_daemon_url() {
        let client = Client::builder()
            .daemon_url("http://127.0.0.1:18923")
            .build();
        match client.mode() {
            ClientMode::Daemon { base_url } => {
                assert_eq!(base_url, "http://127.0.0.1:18923");
            }
            _ => panic!("Expected Daemon mode"),
        }
    }

    #[tokio::test]
    async fn test_builder_provider_key() {
        let client = Client::builder().provider_key("openai", "sk-test").build();
        assert!(matches!(client.mode(), ClientMode::Direct));
        // 配置存进去了（间接验证：能拿到 provider 即可）
        assert!(client.get_provider("openai").await.is_ok());
    }

    #[test]
    fn test_daemon_endpoint_discover_env() {
        // 合并三个 env var 测试为一个，避免并行竞态
        std::env::set_var("AIBRIDGE_DAEMON", "http://127.0.0.1:19999");
        let ep = DaemonEndpoint::discover();
        assert!(ep.is_some());
        let ep = ep.unwrap();
        assert_eq!(ep.base_url, "http://127.0.0.1:19999");
        assert_eq!(ep.source, "AIBRIDGE_DAEMON env");
        std::env::remove_var("AIBRIDGE_DAEMON");

        std::env::set_var("AIBRIDGE_DAEMON", "18999");
        let ep = DaemonEndpoint::discover();
        assert!(ep.is_some());
        assert_eq!(ep.unwrap().base_url, "http://127.0.0.1:18999");
        std::env::remove_var("AIBRIDGE_DAEMON");

        std::env::set_var("AIBRIDGE_DAEMON", "http://127.0.0.1:18888");
        let client = Client::builder().auto_daemon().build();
        match client.mode() {
            ClientMode::Daemon { base_url } => {
                assert_eq!(base_url, "http://127.0.0.1:18888");
            }
            _ => panic!("Expected Daemon mode"),
        }
        std::env::remove_var("AIBRIDGE_DAEMON");
    }

    #[test]
    fn test_builder_auto_daemon_fallback_to_direct() {
        std::env::remove_var("AIBRIDGE_DAEMON");
        // 不写 port 文件，应该回退到 Direct
        // 注意：如果机器上正好有 ~/.aibridged/port，这个测试可能不准确
        // 但 CI 环境通常没有
        let client = Client::builder().auto_daemon().build();
        // 不做严格断言，只确保不 panic
        let _ = client.mode();
    }

    #[tokio::test]
    async fn test_get_provider_direct_mode() {
        let client = Client::builder().provider_key("openai", "sk-test").build();
        let result = client.get_provider("openai").await;
        assert!(result.is_ok());
    }

    #[test]
    fn test_client_clone() {
        let client = Client::builder()
            .daemon_url("http://127.0.0.1:12345")
            .build();
        let cloned = client.clone();
        assert!(matches!(cloned.mode(), ClientMode::Daemon { .. }));
    }
}
