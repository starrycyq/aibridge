use async_trait::async_trait;
use futures::stream::BoxStream;
use hmac::{Hmac, Mac};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{AiError, Result};
use crate::message::*;
use crate::provider::{Provider, ProviderConfig};

#[derive(Debug, Serialize)]
struct BedrockRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    anthropic_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    messages: Option<Vec<BedrockMessage>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
}

#[derive(Debug, Serialize)]
struct BedrockMessage {
    role: String,
    content: Vec<BedrockContent>,
}

#[derive(Debug, Serialize)]
struct BedrockContent {
    #[serde(rename = "type")]
    content_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BedrockResponse {
    #[serde(default)]
    content: Vec<BedrockContentBlock>,
    #[serde(default)]
    stop_reason: Option<String>,
    #[serde(default)]
    usage: Option<BedrockUsage>,
}

#[derive(Debug, Deserialize)]
struct BedrockContentBlock {
    #[serde(rename = "type")]
    block_type: String,
    #[serde(default)]
    text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BedrockUsage {
    #[serde(default)]
    input_tokens: Option<i32>,
    #[serde(default)]
    output_tokens: Option<i32>,
}

pub struct AwsBedrockProvider {
    http: Client,
    access_key: String,
    _secret_key: String,
    _region: String,
    _session_token: Option<String>,
    base_url: String,
}

impl AwsBedrockProvider {
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let access_key = config
            .api_key
            .or_else(|| std::env::var("AWS_ACCESS_KEY_ID").ok())
            .ok_or_else(|| AiError::ApiKeyMissing {
                provider: "aws-bedrock".into(),
                env_var: "AWS_ACCESS_KEY_ID".into(),
            })?;

        let secret_key = config
            .aws_secret_key
            .clone()
            .or_else(|| std::env::var("AWS_SECRET_ACCESS_KEY").ok())
            .ok_or_else(|| AiError::ApiKeyMissing {
                provider: "aws-bedrock".into(),
                env_var: "AWS_SECRET_ACCESS_KEY".into(),
            })?;

        let region = config
            .region
            .clone()
            .or_else(|| std::env::var("AWS_REGION").ok())
            .or_else(|| std::env::var("AWS_DEFAULT_REGION").ok())
            .unwrap_or_else(|| "us-east-1".into());

        let session_token = config
            .aws_session_token
            .clone()
            .or_else(|| std::env::var("AWS_SESSION_TOKEN").ok());

        let base_url = config.base_url.unwrap_or_else(|| {
            format!(
                "https://bedrock-runtime.{region}.amazonaws.com",
                region = region
            )
        });

        Ok(Self {
            http: Client::builder()
                .timeout(std::time::Duration::from_secs(120))
                .build()
                .unwrap_or_else(|_| Client::new()),
            access_key,
            _secret_key: secret_key,
            _region: region,
            _session_token: session_token,
            base_url,
        })
    }

    fn convert_messages(messages: &[ChatMessage]) -> (Option<String>, Vec<BedrockMessage>) {
        let mut system = None;
        let mut converted = Vec::new();

        for msg in messages {
            match msg.role.as_str() {
                "system" => system = msg.content.clone(),
                "user" => {
                    converted.push(BedrockMessage {
                        role: "user".into(),
                        content: vec![BedrockContent {
                            content_type: "text".into(),
                            text: msg.content.clone(),
                        }],
                    });
                }
                "assistant" => {
                    converted.push(BedrockMessage {
                        role: "assistant".into(),
                        content: vec![BedrockContent {
                            content_type: "text".into(),
                            text: msg.content.clone(),
                        }],
                    });
                }
                _ => {}
            }
        }

        (system, converted)
    }
}

#[async_trait]
impl Provider for AwsBedrockProvider {
    fn name(&self) -> &str {
        "aws-bedrock"
    }

    async fn chat_completions_create(
        &self,
        model: &str,
        messages: &[ChatMessage],
        _tools: &[Tool],
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        _extra: Option<serde_json::Value>,
    ) -> Result<ChatCompletionResponse> {
        let (system, converted_messages) = Self::convert_messages(messages);

        let req = BedrockRequest {
            anthropic_version: Some("bedrock-2023-05-31".into()),
            max_tokens,
            messages: Some(converted_messages),
            temperature,
            system,
        };

        let url = format!(
            "{}/model/{}:invoke",
            self.base_url.trim_end_matches('/'),
            model
        );

        let body = serde_json::to_string(&req)?;
        let (auth, amz_date, amz_token) = self.sign_request("POST", &url, &body).await?;

        let mut builder = self
            .http
            .post(&url)
            .header("Content-Type", "application/json")
            .header("Authorization", &auth)
            .header("X-Amz-Date", &amz_date);

        if let Some(token) = &amz_token {
            builder = builder.header("X-Amz-Security-Token", token);
        }

        let resp = builder.body(body).send().await?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AiError::ProviderError {
                provider: "aws-bedrock".into(),
                message: format!("HTTP {status}: {body}"),
            });
        }

        let raw: BedrockResponse = resp.json().await?;
        let text = raw
            .content
            .iter()
            .filter(|b| b.block_type == "text")
            .filter_map(|b| b.text.clone())
            .collect::<Vec<_>>()
            .join("");

        Ok(ChatCompletionResponse {
            id: uuid::Uuid::new_v4().to_string(),
            object: "chat.completion".into(),
            created: chrono::Utc::now().timestamp(),
            model: model.into(),
            choices: vec![Choice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".into(),
                    content: if text.is_empty() { None } else { Some(text) },
                    tool_calls: None,
                    tool_call_id: None,
                    name: None,
                    refusal: None,
                },
                finish_reason: raw.stop_reason,
            }],
            usage: raw.usage.map(|u| Usage {
                prompt_tokens: u.input_tokens,
                completion_tokens: u.output_tokens,
                total_tokens: u.input_tokens.zip(u.output_tokens).map(|(i, o)| i + o),
                completion_tokens_details: None,
                prompt_tokens_details: None,
            }),
            intermediate_responses: None,
            tool_policy_events: None,
            tool_events: None,
        })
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
            "AWS Bedrock streaming not yet implemented".into(),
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
            "AWS Bedrock streaming not yet implemented".into(),
        ))
    }
}

impl AwsBedrockProvider {
    fn hex_encode(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{:02x}", b)).collect()
    }

    fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
        let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("hmac key");
        mac.update(data);
        mac.finalize().into_bytes().to_vec()
    }

    async fn sign_request(
        &self,
        method: &str,
        url: &str,
        body: &str,
    ) -> Result<(String, String, Option<String>)> {
        // 解析 URL 提取 host 和 path
        let (host, path) = if let Some(rest) = url.strip_prefix("https://") {
            let (h, p) = rest.split_once('/').unwrap_or((rest, ""));
            (h.to_string(), format!("/{}", p))
        } else if let Some(rest) = url.strip_prefix("http://") {
            let (h, p) = rest.split_once('/').unwrap_or((rest, ""));
            (h.to_string(), format!("/{}", p))
        } else {
            return Err(AiError::ProviderError {
                provider: "aws-bedrock".into(),
                message: "invalid URL scheme".into(),
            });
        };

        let now = chrono::Utc::now();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();
        let service = "bedrock";
        let region = self._region.clone();

        // SHA256 hash of body
        let payload_hash = Sha256::digest(body.as_bytes());
        let payload_hash_hex = Self::hex_encode(&payload_hash);

        // Canonical headers
        let mut canonical_headers = format!("host:{}\n", host);
        let mut signed_headers = "host".to_string();

        if let Some(token) = &self._session_token {
            canonical_headers.push_str(&format!("x-amz-security-token:{}\n", token));
            signed_headers.push_str(";x-amz-security-token");
        }

        canonical_headers.push_str(&format!("x-amz-date:{}\n", amz_date));
        signed_headers.push_str(";x-amz-date");

        // Canonical request
        let canonical_request = format!(
            "{}\n{}\n\n{}\n{}\n{}",
            method, path, canonical_headers, signed_headers, payload_hash_hex
        );

        // String to sign
        let credential_scope = format!("{}/{}/{}/aws4_request", date_stamp, region, service);
        let canonical_request_hash = Sha256::digest(canonical_request.as_bytes());
        let canonical_request_hash_hex = Self::hex_encode(&canonical_request_hash);

        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{}\n{}\n{}",
            amz_date, credential_scope, canonical_request_hash_hex
        );

        // Signing key: kDate → kRegion → kService → kSigning
        let secret = format!("AWS4{}", self._secret_key.clone());
        let k_date = Self::hmac_sha256(secret.as_bytes(), date_stamp.as_bytes());
        let k_region = Self::hmac_sha256(&k_date, region.as_bytes());
        let k_service = Self::hmac_sha256(&k_region, service.as_bytes());
        let k_signing = Self::hmac_sha256(&k_service, b"aws4_request");

        // Signature
        let signature_bytes = Self::hmac_sha256(&k_signing, string_to_sign.as_bytes());
        let signature = Self::hex_encode(&signature_bytes);

        let authorization = format!(
            "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}",
            self.access_key, credential_scope, signed_headers, signature
        );

        Ok((authorization, amz_date, self._session_token.clone()))
    }
}
