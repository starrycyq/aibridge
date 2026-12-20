use async_trait::async_trait;
use futures::stream::BoxStream;
use reqwest::Client;
use serde::Deserialize;

use crate::error::{AiError, Result};
use crate::message::*;
use crate::provider::{AudioProvider, ProviderConfig};

#[derive(Debug, Deserialize)]
struct DeepgramResponse {
    #[serde(default)]
    results: Option<DeepgramResults>,
}

#[derive(Debug, Deserialize)]
struct DeepgramResults {
    #[serde(default)]
    channels: Vec<DeepgramChannel>,
    #[serde(default)]
    utterances: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Deserialize)]
struct DeepgramChannel {
    #[serde(default)]
    alternatives: Vec<DeepgramAlternative>,
}

#[derive(Debug, Deserialize)]
struct DeepgramAlternative {
    #[serde(default)]
    transcript: String,
    #[serde(default)]
    confidence: Option<f64>,
    #[serde(default)]
    words: Vec<DeepgramWord>,
}

#[derive(Debug, Deserialize)]
struct DeepgramWord {
    word: String,
    start: f64,
    end: f64,
    #[serde(default)]
    confidence: Option<f64>,
    #[serde(default)]
    speaker: Option<i32>,
}

pub struct DeepgramProvider {
    http: Client,
    api_key: String,
    base_url: String,
}

impl DeepgramProvider {
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key = config.api_key.ok_or_else(|| AiError::ApiKeyMissing {
            provider: "deepgram".into(),
            env_var: "DEEPGRAM_API_KEY".into(),
        })?;

        let base_url = config
            .base_url
            .unwrap_or_else(|| "https://api.deepgram.com/v1".into());

        Ok(Self {
            http: Client::new(),
            api_key,
            base_url,
        })
    }
}

#[async_trait]
impl AudioProvider for DeepgramProvider {
    fn name(&self) -> &str {
        "deepgram"
    }

    async fn transcriptions_create(
        &self,
        model: &str,
        audio_data: Vec<u8>,
        filename: Option<&str>,
        language: Option<&str>,
        _prompt: Option<&str>,
        _temperature: Option<f64>,
        _extra: Option<serde_json::Value>,
    ) -> Result<TranscriptionResult> {
        let url = format!(
            "{}/listen?model={}&language={}",
            self.base_url.trim_end_matches('/'),
            model,
            language.unwrap_or("en")
        );

        let content_type = if let Some(fname) = filename {
            let ext = fname.rsplit('.').next().unwrap_or("wav");
            match ext {
                "mp3" => "audio/mpeg",
                "wav" => "audio/wav",
                "ogg" => "audio/ogg",
                "flac" => "audio/flac",
                "webm" => "audio/webm",
                "m4a" => "audio/mp4",
                _ => "audio/wav",
            }
        } else {
            "audio/wav"
        };

        let resp = self
            .http
            .post(&url)
            .header("Authorization", format!("Token {}", self.api_key))
            .header("Content-Type", content_type)
            .body(audio_data)
            .send()
            .await?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AiError::ProviderError {
                provider: "deepgram".into(),
                message: format!("HTTP {status}: {body}"),
            });
        }

        let raw: DeepgramResponse = resp.json().await?;
        let results = raw.results.unwrap_or(DeepgramResults {
            channels: vec![],
            utterances: None,
        });

        let text = results
            .channels
            .first()
            .and_then(|c| c.alternatives.first())
            .map(|a| a.transcript.clone())
            .unwrap_or_default();

        let confidence = results
            .channels
            .first()
            .and_then(|c| c.alternatives.first())
            .and_then(|a| a.confidence);

        let words: Vec<TranscriptionWord> = results
            .channels
            .first()
            .and_then(|c| c.alternatives.first())
            .map(|a| {
                a.words
                    .iter()
                    .map(|w| TranscriptionWord {
                        word: w.word.clone(),
                        start: w.start,
                        end: w.end,
                        confidence: w.confidence,
                        speaker: w.speaker,
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(TranscriptionResult {
            text,
            language: language.map(|s| s.to_string()),
            confidence,
            duration: None,
            segments: None,
            words: if words.is_empty() { None } else { Some(words) },
            utterances: results.utterances,
            metadata: None,
        })
    }

    async fn transcriptions_create_stream(
        &self,
        _model: &str,
        _audio_data: Vec<u8>,
        _filename: Option<&str>,
        _language: Option<&str>,
        _prompt: Option<&str>,
        _temperature: Option<f64>,
        _extra: Option<serde_json::Value>,
    ) -> Result<BoxStream<'static, Result<StreamingTranscriptionChunk>>> {
        Err(AiError::Audio(
            "Deepgram streaming via WebSocket not yet implemented in CLI mode".into(),
        ))
    }
}
