pub mod anthropic;
pub mod bailian_image;
pub mod bailian_voice;
pub mod cohere;
pub mod deepgram;
pub mod gemini;
pub mod image;
pub mod mistral;
pub mod modelscope_image;
pub mod openai_compat;
pub mod teleai_video;
pub mod video;

mod aws;
mod google;

use crate::error::{AiError, Result};
use crate::provider::{ImageProvider, Provider, ProviderConfig, TTSProvider, VideoProvider};
use crate::providers::anthropic::AnthropicProvider;
use crate::providers::aws::AwsBedrockProvider;
use crate::providers::bailian_image::BailianImageProvider;
use crate::providers::bailian_voice::BailianVoiceProvider;
use crate::providers::cohere::CohereProvider;
use crate::providers::gemini::GeminiProvider;
use crate::providers::google::GoogleProvider;
use crate::providers::image::AgnesImageProvider;
use crate::providers::mistral::MistralProvider;
use crate::providers::modelscope_image::ModelScopeImageProvider;
use crate::providers::openai_compat::OpenAiCompatProvider;
use crate::providers::teleai_video::TeleaiVideoProvider;
use crate::providers::video::AgnesVideoProvider;

/// 每个 provider 的默认模型（UI 模型下拉只能拿到 "provider:*"，服务端展开为真实模型名）
pub fn default_model(provider: &str) -> &'static str {
    match provider {
        "openai" => "gpt-4o",
        "anthropic" => "claude-sonnet-4-20250514",
        "deepseek" => "deepseek-chat",
        "qwen" | "tongyi" => "glm-5.4",
        "zhipu" => "glm-4.7-flash",
        "agnes" => "agnes-2.5-flash",
        "groq" => "llama-3.3-70b-versatile",
        "modelscope" => "XingChen-AGI/Xing4.0-29B-A4B",
        "volc" => "deepseek-v4-1-flash-261214",
        "hunyuan" => "hy4-flash",
        "teleai" => "xing4.1-preview",
        "xfyun" => "spark-x2.6-4b",
        _ => "default",
    }
}

pub const PROVIDER_ENV_MAP: &[(&str, &str)] = &[
    ("openai", "OPENAI_API_KEY"),
    ("anthropic", "ANTHROPIC_API_KEY"),
    ("google", "GOOGLE_API_KEY"),
    ("gemini", "GEMINI_API_KEY"),
    ("deepseek", "DEEPSEEK_API_KEY"),
    ("groq", "GROQ_API_KEY"),
    ("mistral", "MISTRAL_API_KEY"),
    ("cohere", "COHERE_API_KEY"),
    ("ollama", ""),
    ("lmstudio", ""),
    ("fireworks", "FIREWORKS_API_KEY"),
    ("together", "TOGETHER_API_KEY"),
    ("xai", "XAI_API_KEY"),
    ("azure", "AZURE_API_KEY"),
    ("nebius", "NEBIUS_API_KEY"),
    ("sambanova", "SAMBANOVA_API_KEY"),
    ("cerebras", "CEREBRAS_API_KEY"),
    ("huggingface", "HF_TOKEN"),
    ("openrouter", "OPENROUTER_API_KEY"),
    ("requesty", "REQUESTY_API_KEY"),
    ("crusoe", "CRUSOE_API_KEY"),
    ("edenai", "EDENAI_API_KEY"),
    ("featherless", "FEATHERLESS_API_KEY"),
    ("inception", "INCEPTION_API_KEY"),
    ("watsonx", "WATSONX_API_KEY"),
    ("tongyi", "DASHSCOPE_API_KEY"),
    ("deepgram", "DEEPGRAM_API_KEY"),
    ("aws-bedrock", "AWS_ACCESS_KEY_ID"),
    ("vertexai", "VERTEXAI_API_KEY"),
    ("zhipu", "ZHIPU_API_KEY"),
    ("agnes", "AGNES_API_KEY"),
    ("modelscope", "MODELSCOPE_API_KEY"),
    ("volc", "VOLC_API_KEY"),
    ("hunyuan", "HUNYUAN_API_KEY"),
    ("teleai", "TELEAI_API_KEY"),
    ("xfyun", "XFYUN_API_KEY"),
];

pub const PROVIDER_BASE_URLS: &[(&str, &str)] = &[
    ("openai", "https://api.openai.com/v1"),
    ("deepseek", "https://api.deepseek.com/v1"),
    ("groq", "https://api.groq.com/openai/v1"),
    ("ollama", "http://localhost:11434/v1"),
    ("lmstudio", "http://localhost:1234/v1"),
    ("fireworks", "https://api.fireworks.ai/inference/v1"),
    ("together", "https://api.together.xyz/v1"),
    ("nebius", "https://api.studio.nebius.ai/v1"),
    ("sambanova", "https://api.sambanova.ai/v1"),
    ("openrouter", "https://openrouter.ai/api/v1"),
    ("requesty", "https://api.requesty.ai/v1"),
    ("featherless", "https://api.featherless.ai/v1"),
    ("cerebras", "https://api.cerebras.ai/v1"),
    ("crusoe", "https://api.crusoecloud.com/v1"),
    ("xai", "https://api.x.ai/v1"),
    ("huggingface", "https://api-inference.huggingface.co/v1"),
    ("edenai", "https://api.edenai.run/v2"),
    ("inception", "https://api.inceptionlabs.ai/v1"),
    ("watsonx", "https://us-south.ml.cloud.ibm.com/ml/v1"),
    (
        "tongyi",
        "https://dashscope.aliyuncs.com/compatible-mode/v1",
    ),
    ("mistral", "https://api.mistral.ai/v1"),
    ("cohere", "https://api.cohere.ai/v1"),
    ("zhipu", "https://open.bigmodel.cn/api/paas/v4"),
    ("agnes", "https://apihub.agnes-ai.com/v1"),
    ("modelscope", "https://api-inference.modelscope.cn/v1"),
    ("volc", "https://ark.cn-beijing.volces.com/api/v3"),
    ("hunyuan", "https://tokenhub.tencentmaas.com/v1"),
    ("teleai", "https://api-maas.teleai.com.cn/v1"),
    ("xfyun", "https://maas-api.cn-huabei-1.xf-yun.com/v2"),
];

const OPENAI_COMPAT_PROVIDERS: &[&str] = &[
    "openai",
    "deepseek",
    "groq",
    "ollama",
    "lmstudio",
    "fireworks",
    "together",
    "nebius",
    "sambanova",
    "openrouter",
    "requesty",
    "featherless",
    "cerebras",
    "crusoe",
    "xai",
    "huggingface",
    "edenai",
    "inception",
    "watsonx",
    "tongyi",
    "azure",
    "zhipu",
    "agnes",
    "modelscope",
    "volc",
    "hunyuan",
    "teleai",
    "xfyun",
];

#[allow(dead_code)]
const NATIVE_PROVIDERS: &[&str] = &[
    "anthropic",
    "gemini",
    "cohere",
    "mistral",
    "deepgram",
    "aws-bedrock",
    "google",
    "vertexai",
];

pub fn create_provider(
    provider_key: &str,
    mut config: ProviderConfig,
) -> Result<Box<dyn Provider>> {
    if cfg!(feature = "cli") {
        let _ = dotenvy::dotenv();
    }

    if config.api_key.is_none() {
        if let Some((_, env_var)) = PROVIDER_ENV_MAP.iter().find(|(k, _)| *k == provider_key) {
            if !env_var.is_empty() {
                config.api_key = std::env::var(env_var).ok();
            }
        }
    }

    if config.base_url.is_none() {
        if let Some((_, url)) = PROVIDER_BASE_URLS.iter().find(|(k, _)| *k == provider_key) {
            config.base_url = Some(url.to_string());
        }
    }

    match provider_key {
        "anthropic" => Ok(Box::new(AnthropicProvider::new(config)?)),
        "gemini" | "vertexai" => Ok(Box::new(GeminiProvider::new(provider_key, config)?)),
        "cohere" => Ok(Box::new(CohereProvider::new(config)?)),
        "deepgram" => Err(AiError::ProviderError {
            provider: "deepgram".into(),
            message:
                "Deepgram is an audio-only provider. Use client.transcriptions_create() instead."
                    .into(),
        }),
        "mistral" => Ok(Box::new(MistralProvider::new(config)?)),
        "aws-bedrock" => Ok(Box::new(AwsBedrockProvider::new(config)?)),
        "google" => Ok(Box::new(GoogleProvider::new(config)?)),
        _ => {
            if OPENAI_COMPAT_PROVIDERS.contains(&provider_key) || config.base_url.is_some() {
                // 已知 OpenAI 兼容 provider，或自定义 provider（有 base_url）
                let api_key = config.api_key.clone().unwrap_or_default();
                let base_url = config.base_url.clone().unwrap_or_default();
                Ok(Box::new(OpenAiCompatProvider::new(
                    provider_key,
                    base_url,
                    api_key,
                    config.extra_headers.clone(),
                )?))
            } else {
                Err(AiError::ProviderNotFound {
                    provider: provider_key.into(),
                    available: PROVIDER_ENV_MAP
                        .iter()
                        .map(|(k, _)| *k)
                        .collect::<Vec<_>>()
                        .join(", "),
                })
            }
        }
    }
}

pub fn supported_providers() -> Vec<&'static str> {
    PROVIDER_ENV_MAP.iter().map(|(k, _)| *k).collect()
}

/// 创建图像 provider（当前仅 agnes，OpenAI 兼容 /images/generations）
pub fn create_image_provider(
    provider_key: &str,
    mut config: ProviderConfig,
) -> Result<Box<dyn ImageProvider>> {
    if config.api_key.is_none() {
        if let Some((_, env_var)) = PROVIDER_ENV_MAP.iter().find(|(k, _)| *k == provider_key) {
            if !env_var.is_empty() {
                config.api_key = std::env::var(env_var).ok();
            }
        }
    }
    if config.base_url.is_none() {
        if let Some((_, url)) = PROVIDER_BASE_URLS.iter().find(|(k, _)| *k == provider_key) {
            config.base_url = Some(url.to_string());
        }
    }

    match provider_key {
        "agnes" => Ok(Box::new(AgnesImageProvider::new(config)?)),
        "modelscope" => Ok(Box::new(ModelScopeImageProvider::new(config)?)),
        "tongyi" => Ok(Box::new(BailianImageProvider::new(config)?)),
        other => Err(AiError::ProviderNotFound {
            provider: other.into(),
            available: "agnes".into(),
        }),
    }
}

/// 创建视频 provider（当前仅 agnes，POST /videos 异步提交 + 轮询）
pub fn create_video_provider(
    provider_key: &str,
    mut config: ProviderConfig,
) -> Result<Box<dyn VideoProvider>> {
    if config.api_key.is_none() {
        if let Some((_, env_var)) = PROVIDER_ENV_MAP.iter().find(|(k, _)| *k == provider_key) {
            if !env_var.is_empty() {
                config.api_key = std::env::var(env_var).ok();
            }
        }
    }
    if config.base_url.is_none() {
        if let Some((_, url)) = PROVIDER_BASE_URLS.iter().find(|(k, _)| *k == provider_key) {
            config.base_url = Some(url.to_string());
        }
    }

    match provider_key {
        "agnes" => Ok(Box::new(AgnesVideoProvider::new(config)?)),
        "teleai" => Ok(Box::new(TeleaiVideoProvider::new(config)?)),
        other => Err(AiError::ProviderNotFound {
            provider: other.into(),
            available: "agnes".into(),
        }),
    }
}

/// 图像/视频模型的默认值（ctx 与 CLI 用）
pub fn default_media_model(kind: &str) -> &'static str {
    match kind {
        "image" => "agnes-image-2.1-flash",
        "video" => "agnes-video-2.5-flash",
        _ => "agnes-2.5-flash",
    }
}

/// 创建语音 provider（ASR + TTS，当前仅 tongyi/百炼）
pub fn create_voice_provider(
    provider_key: &str,
    mut config: ProviderConfig,
) -> Result<Box<dyn TTSProvider>> {
    if config.api_key.is_none() {
        if let Some((_, env_var)) = PROVIDER_ENV_MAP.iter().find(|(k, _)| *k == provider_key) {
            if !env_var.is_empty() {
                config.api_key = std::env::var(env_var).ok();
            }
        }
    }
    if config.base_url.is_none() {
        if let Some((_, url)) = PROVIDER_BASE_URLS.iter().find(|(k, _)| *k == provider_key) {
            config.base_url = Some(url.to_string());
        }
    }

    match provider_key {
        "tongyi" => Ok(Box::new(BailianVoiceProvider::new(config)?)),
        other => Err(AiError::ProviderNotFound {
            provider: other.into(),
            available: "tongyi".into(),
        }),
    }
}

pub use bailian_voice::TTSResult;
