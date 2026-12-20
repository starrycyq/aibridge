use thiserror::Error;

#[derive(Error, Debug)]
pub enum AiError {
    #[error("Provider '{provider}' not found. Available: {available}")]
    ProviderNotFound { provider: String, available: String },

    #[error("Model format invalid: '{model}'. Expected 'provider:model-name'")]
    InvalidModelFormat { model: String },

    #[error("API key missing for provider '{provider}'. Set {env_var} or pass in config.")]
    ApiKeyMissing { provider: String, env_var: String },

    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Provider error ({provider}): {message}")]
    ProviderError { provider: String, message: String },

    #[error("Stream error: {0}")]
    Stream(String),

    #[error("Tool error: {0}")]
    Tool(String),

    #[error("Agent error: {0}")]
    Agent(String),

    #[error("State error: {0}")]
    State(String),

    #[error("Artifact error: {0}")]
    Artifact(String),

    #[error("Audio/ASR error: {0}")]
    Audio(String),

    #[error("MCP error: {0}")]
    MCP(String),

    #[error("Tracing error: {0}")]
    Tracing(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Daemon HTTP error: {0}")]
    DaemonHttp(String),

    #[error("Operation requires daemon mode but client is in direct mode")]
    DaemonModeRequired,
}

pub type Result<T> = std::result::Result<T, AiError>;
