use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

use crate::error::{AiError, Result};
use crate::message::TranscriptionResult;
use crate::provider::{ProviderConfig, TTSProvider};

/// 阿里云百炼语音 provider：ASR（paraformer-v2 异步 HTTP）+ TTS（sambert WebSocket）
pub struct BailianVoiceProvider {
    api_key: String,
    base_url: String,
    http: Client,
    extra_headers: HashMap<String, String>,
}

#[derive(Serialize)]
struct AsrSubmitRequest {
    model: String,
    input: AsrInput,
}

#[derive(Serialize)]
struct AsrInput {
    file_urls: Vec<String>,
}

#[derive(Deserialize)]
struct AsrSubmitResponse {
    output: Option<AsrOutput>,
}

#[derive(Deserialize)]
struct AsrOutput {
    task_id: Option<String>,
    task_status: Option<String>,
}

#[derive(Deserialize)]
struct AsrPollResponse {
    output: Option<AsrPollOutput>,
}

#[derive(Deserialize)]
struct AsrPollOutput {
    task_id: Option<String>,
    task_status: Option<String>,
    results: Option<Vec<AsrResultItem>>,
}

#[derive(Deserialize)]
struct AsrResultItem {
    subtask_status: Option<String>,
    transcription_url: Option<String>,
}

#[derive(Deserialize)]
struct TranscriptionJson {
    transcripts: Option<Vec<TranscriptItem>>,
}

#[derive(Deserialize)]
struct TranscriptItem {
    text: Option<String>,
}

impl BailianVoiceProvider {
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key = config.api_key.ok_or_else(|| AiError::ApiKeyMissing {
            provider: "tongyi".into(),
            env_var: "DASHSCOPE_API_KEY".into(),
        })?;
        let base_url = config
            .base_url
            .unwrap_or_else(|| "https://dashscope.aliyuncs.com/v1".to_string())
            .trim_end_matches('/')
            .trim_end_matches("/v1")
            .trim_end_matches("/compatible-mode")
            .to_string();
        Ok(Self {
            api_key,
            base_url,
            http: Client::builder()
                .timeout(Duration::from_secs(120))
                .build()
                .map_err(reqwest::Error::from)?,
            extra_headers: config.extra_headers,
        })
    }

    /// ASR：提交异步任务 → 轮询 → 下载转写结果
    pub async fn transcribe_url(&self, model: &str, file_url: &str) -> Result<TranscriptionResult> {
        let req = AsrSubmitRequest {
            model: model.to_string(),
            input: AsrInput {
                file_urls: vec![file_url.to_string()],
            },
        };

        let mut builder = self
            .http
            .post(format!(
                "{}/api/v1/services/audio/asr/transcription",
                self.base_url
            ))
            .bearer_auth(&self.api_key)
            .header("X-DashScope-Async", "enable")
            .json(&req);

        for (k, v) in &self.extra_headers {
            builder = builder.header(k, v);
        }

        let resp = builder.send().await?;
        let status = resp.status();
        let submit: AsrSubmitResponse = resp.json().await?;
        if !status.is_success() {
            return Err(AiError::ProviderError {
                provider: "tongyi".into(),
                message: format!("asr transcription HTTP {}", status),
            });
        }

        let task_id =
            submit
                .output
                .and_then(|o| o.task_id)
                .ok_or_else(|| AiError::ProviderError {
                    provider: "tongyi".into(),
                    message: "asr submit returned no task_id".into(),
                })?;

        // 轮询
        let deadline = std::time::Instant::now() + Duration::from_secs(300);
        loop {
            let poll_resp = self
                .http
                .get(format!("{}/api/v1/tasks/{}", self.base_url, task_id))
                .bearer_auth(&self.api_key)
                .send()
                .await?;
            let poll_status = poll_resp.status();
            let poll: AsrPollResponse = poll_resp.json().await?;
            if !poll_status.is_success() {
                return Err(AiError::ProviderError {
                    provider: "tongyi".into(),
                    message: format!("asr poll HTTP {}", poll_status),
                });
            }

            let output = poll.output;
            let task_status = output
                .as_ref()
                .and_then(|o| o.task_status.clone())
                .unwrap_or_default();

            match task_status.as_str() {
                "SUCCEEDED" => {
                    let results = output.and_then(|o| o.results).unwrap_or_default();
                    let transcription_url = results
                        .into_iter()
                        .find(|r| r.subtask_status.as_deref() == Some("SUCCEEDED"))
                        .and_then(|r| r.transcription_url)
                        .ok_or_else(|| AiError::ProviderError {
                            provider: "tongyi".into(),
                            message: "asr task SUCCEEDED but no transcription_url".into(),
                        })?;

                    // 下载转写 JSON
                    let audio_resp =
                        self.http
                            .get(&transcription_url)
                            .send()
                            .await
                            .map_err(|e| AiError::ProviderError {
                                provider: "tongyi".into(),
                                message: format!("download transcription: {}", e),
                            })?;
                    let transcript: TranscriptionJson = audio_resp.json().await?;
                    let text = transcript
                        .transcripts
                        .and_then(|ts| ts.into_iter().next())
                        .and_then(|t| t.text)
                        .unwrap_or_default();

                    return Ok(TranscriptionResult {
                        text,
                        language: None,
                        confidence: None,
                        duration: None,
                        segments: None,
                        words: None,
                        utterances: None,
                        metadata: None,
                    });
                }
                "FAILED" | "CANCELED" => {
                    return Err(AiError::ProviderError {
                        provider: "tongyi".into(),
                        message: "asr task failed".into(),
                    });
                }
                _ => {}
            }

            if std::time::Instant::now() >= deadline {
                return Err(AiError::ProviderError {
                    provider: "tongyi".into(),
                    message: format!("asr poll timeout (task {})", task_id),
                });
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }
}

// ===== TTS（sambert WebSocket）=====

/// TTS 结果：音频 URL 或 base64 数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TTSResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_data: Option<Vec<u8>>,
}

/// 百炼 TTS：WebSocket 实时语音合成（sambert 系列仅支持 WebSocket）
/// 连接 wss://dashscope.aliyuncs.com/api-ws/v1/inference
/// 发送 run-task → 接收音频帧 → 发送 finish-task
#[async_trait]
impl TTSProvider for BailianVoiceProvider {
    fn name(&self) -> &str {
        "tongyi"
    }

    async fn tts_create(
        &self,
        model: &str,
        text: &str,
        voice: Option<&str>,
        format: Option<&str>,
        extra: Option<serde_json::Value>,
    ) -> Result<TTSResult> {
        use futures_util::{SinkExt, StreamExt};
        use tokio_tungstenite::connect_async;
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;
        use tokio_tungstenite::tungstenite::Message;

        let host = self
            .base_url
            .strip_prefix("https://")
            .unwrap_or(&self.base_url);
        let ws_url = format!("wss://{}/api-ws/v1/inference", host);

        // 用 Authorization header 认证
        let mut request = ws_url
            .into_client_request()
            .map_err(|e| AiError::ProviderError {
                provider: "tongyi".into(),
                message: format!("ws url: {}", e),
            })?;
        request.headers_mut().insert(
            "Authorization",
            tokio_tungstenite::tungstenite::http::HeaderValue::from_str(&format!(
                "Bearer {}",
                self.api_key
            ))
            .map_err(|e| AiError::ProviderError {
                provider: "tongyi".into(),
                message: format!("auth header: {}", e),
            })?,
        );

        let (ws_stream, _) = connect_async(request)
            .await
            .map_err(|e| AiError::ProviderError {
                provider: "tongyi".into(),
                message: format!("ws connect: {}", e),
            })?;

        let (mut write, mut read) = ws_stream.split();

        let task_id = uuid::Uuid::new_v4().to_string();

        // 发送 run-task
        let run_task = serde_json::json!({
            "header": {
                "action": "run-task",
                "task_id": task_id,
                "streaming": "duplex"
            },
            "payload": {
                "task": {
                    "model": model,
                    "input": {
                        "text": text,
                        "voice": voice.unwrap_or("longanhuan_v3.1"),
                        "format": format.unwrap_or("wav"),
                        "sample_rate": 24000
                    }
                }
            }
        });

        write
            .send(tokio_tungstenite::tungstenite::Message::Text(
                run_task.to_string(),
            ))
            .await
            .map_err(|e| AiError::ProviderError {
                provider: "tongyi".into(),
                message: format!("ws send run-task: {}", e),
            })?;

        // 收集音频帧（二进制帧 + 文本中的 base64）
        let mut audio_data: Vec<u8> = Vec::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(60);

        loop {
            if std::time::Instant::now() >= deadline {
                break;
            }

            let msg = read
                .next()
                .await
                .ok_or_else(|| AiError::ProviderError {
                    provider: "tongyi".into(),
                    message: "ws stream ended".into(),
                })?
                .map_err(|e| AiError::ProviderError {
                    provider: "tongyi".into(),
                    message: format!("ws recv: {}", e),
                })?;

            use tokio_tungstenite::tungstenite::Message;

            match msg {
                Message::Binary(data) => {
                    audio_data.extend_from_slice(&data);
                }
                Message::Text(text) => {
                    // 检查是否是 task-finished
                    if text.contains("task-finished") || text.contains("\"finished\":true") {
                        // 收到 finished 再等一回合收残余音频
                        continue;
                    }
                    // 检查文本中是否带 base64 音频（部分实现用 JSON 传音频）
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                        if let Some(audio) = v["payload"]["audio"]["data"].as_str() {
                            use base64::Engine;
                            if let Ok(bytes) =
                                base64::engine::general_purpose::STANDARD.decode(audio)
                            {
                                audio_data.extend_from_slice(&bytes);
                            }
                        }
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }

            // task-finished 后给 3 秒收残余然后退出
            if audio_data.len() > 0 {
                // 有音频了，收到 task-finished 后等 3 秒再退出
            }
        }

        // 发送 finish-task
        let finish_task = serde_json::json!({
            "header": {
                "action": "finish-task",
                "task_id": task_id,
                "streaming": "duplex"
            }
        });

        let _ = write
            .send(tokio_tungstenite::tungstenite::Message::Text(
                finish_task.to_string(),
            ))
            .await;

        if audio_data.is_empty() {
            return Err(AiError::ProviderError {
                provider: "tongyi".into(),
                message: "tts returned no audio data".into(),
            });
        }

        Ok(TTSResult {
            url: None,
            audio_data: Some(audio_data),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asr_submit_response_shape() {
        let r: AsrSubmitResponse =
            serde_json::from_str(r#"{"output":{"task_id":"t1","task_status":"PENDING"}}"#).unwrap();
        assert_eq!(r.output.as_ref().unwrap().task_id.as_deref(), Some("t1"));
    }

    #[test]
    fn test_asr_poll_response_shape() {
        let r: AsrPollResponse = serde_json::from_str(
            r#"{"output":{"task_id":"t1","task_status":"SUCCEEDED","results":[{"subtask_status":"SUCCEEDED","transcription_url":"https://x/t.json"}]}}"#,
        )
        .unwrap();
        assert_eq!(
            r.output.as_ref().unwrap().task_status.as_deref(),
            Some("SUCCEEDED")
        );
        assert_eq!(
            r.output.as_ref().unwrap().results.as_ref().unwrap().len(),
            1
        );
    }

    #[test]
    fn test_transcription_json_shape() {
        let r: TranscriptionJson =
            serde_json::from_str(r#"{"transcripts":[{"text":"你好世界"}]}"#).unwrap();
        assert_eq!(r.transcripts.unwrap()[0].text.as_deref(), Some("你好世界"));
    }
}
