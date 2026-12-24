pub mod cli;
pub mod client;
pub mod daemon;
pub mod error;
pub mod identifier;
pub mod message;
pub mod provider;
pub mod providers;
pub mod tracing;

pub use client::{Client, ClientBuilder, ClientMode, DaemonEndpoint};
pub use error::{AiError, Result};
pub use message::*;
pub use provider::{
    AudioProvider, ImageProvider, Provider, ProviderConfig, ProviderFactory, TTSProvider,
    VideoProvider,
};

use std::ffi::{CStr, CString};
use std::os::raw::c_char;

#[no_mangle]
pub extern "C" fn aibridge_client_new() -> *mut Client {
    let client = Box::new(Client::new());
    Box::into_raw(client)
}

#[no_mangle]
pub unsafe extern "C" fn aibridge_client_free(ptr: *mut Client) {
    if !ptr.is_null() {
        unsafe {
            drop(Box::from_raw(ptr));
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn aibridge_chat(
    client_ptr: *mut Client,
    model: *const c_char,
    message: *const c_char,
) -> *mut c_char {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let client = unsafe { &mut *client_ptr };
        let model = unsafe { CStr::from_ptr(model) }.to_str().unwrap_or("");
        let message = unsafe { CStr::from_ptr(message) }.to_str().unwrap_or("");

        let rt = tokio::runtime::Runtime::new().unwrap();
        let response = rt.block_on(async {
            client
                .chat_completions_create(
                    model,
                    vec![ChatMessage::user(message)],
                    None,
                    None,
                    None,
                    None,
                )
                .await
        });

        match response {
            Ok(resp) => serde_json::to_string_pretty(&resp).unwrap_or_default(),
            Err(e) => format!("{{\"error\": \"{}\"}}", e),
        }
    }));

    match result {
        Ok(json) => CString::new(json).unwrap_or_default().into_raw(),
        Err(_) => CString::new("{\"error\": \"panic\"}")
            .unwrap_or_default()
            .into_raw(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn aibridge_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}

#[no_mangle]
pub extern "C" fn aibridge_version() -> *const c_char {
    static VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");
    VERSION.as_ptr() as *const c_char
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_model() {
        let (provider, model) = Client::parse_model("openai:gpt-4").unwrap();
        assert_eq!(provider, "openai");
        assert_eq!(model, "gpt-4");
    }

    #[test]
    fn test_parse_model_invalid() {
        assert!(Client::parse_model("no-colon").is_err());
        assert!(Client::parse_model(":").is_err());
    }

    #[test]
    fn test_supported_providers() {
        let providers = Client::supported_providers();
        assert!(providers.contains(&"openai"));
        assert!(providers.contains(&"anthropic"));
        assert!(providers.contains(&"deepgram"));
    }

    #[test]
    fn test_chat_message_constructors() {
        let msg = ChatMessage::user("hello");
        assert_eq!(msg.role, "user");
        assert_eq!(msg.content, Some("hello".into()));

        let msg = ChatMessage::system("be helpful");
        assert_eq!(msg.role, "system");

        let msg = ChatMessage::assistant("hi there");
        assert_eq!(msg.role, "assistant");

        let msg = ChatMessage::tool_result("call-1", "result");
        assert_eq!(msg.role, "tool");
        assert_eq!(msg.tool_call_id, Some("call-1".into()));
    }

    #[test]
    fn test_tool_result_named() {
        let msg = ChatMessage::tool_result_named("call-1", "get_weather", "sunny");
        assert_eq!(msg.role, "tool");
        assert_eq!(msg.tool_call_id, Some("call-1".into()));
        assert_eq!(msg.name, Some("get_weather".into()));
    }

    #[test]
    fn test_chat_completion_response_serialization() {
        let response = ChatCompletionResponse {
            id: "resp-1".into(),
            object: "chat.completion".into(),
            created: 12345,
            model: "gpt-4".into(),
            choices: vec![Choice {
                index: 0,
                message: ChatMessage::assistant("Hello"),
                finish_reason: Some("stop".into()),
            }],
            usage: None,
            intermediate_responses: None,
            tool_policy_events: None,
            tool_events: None,
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("resp-1"));
        assert!(json.contains("chat.completion"));
        assert!(json.contains("Hello"));
    }

    #[test]
    fn test_chat_completion_chunk_serialization() {
        let chunk = ChatCompletionChunk {
            id: "chunk-1".into(),
            object: "chat.completion.chunk".into(),
            created: 12345,
            model: "gpt-4".into(),
            choices: vec![StreamChoice {
                index: 0,
                delta: Delta {
                    role: Some("assistant".into()),
                    content: Some("Hello".into()),
                    tool_calls: None,
                },
                finish_reason: None,
            }],
        };
        let json = serde_json::to_string(&chunk).unwrap();
        assert!(json.contains("chunk-1"));
        assert!(json.contains("chat.completion.chunk"));
    }

    #[test]
    fn test_tool_call_deserialize() {
        let json = r#"{
            "id": "call_123",
            "type": "function",
            "function": {
                "name": "get_weather",
                "arguments": "{\"location\": \"NYC\"}"
            }
        }"#;
        let tc: ToolCall = serde_json::from_str(json).unwrap();
        assert_eq!(tc.id, "call_123");
        assert_eq!(tc.function.name, "get_weather");
        assert_eq!(tc.call_type, "function");
    }

    #[test]
    fn test_tool_serialization() {
        let tool = Tool {
            tool_type: "function".into(),
            function: FunctionSpec {
                name: "echo".into(),
                description: "Echo input".into(),
                parameters: serde_json::json!({"type": "object", "properties": {}}),
            },
        };
        let json = serde_json::to_string(&tool).unwrap();
        assert!(json.contains("echo"));
    }

    #[test]
    fn test_usage_defaults() {
        let usage = Usage {
            prompt_tokens: Some(10),
            completion_tokens: Some(20),
            total_tokens: Some(30),
            completion_tokens_details: None,
            prompt_tokens_details: None,
        };
        assert_eq!(usage.total_tokens, Some(30));
    }

    #[test]
    fn test_transcription_result_defaults() {
        let tr = TranscriptionResult {
            text: "hello world".into(),
            language: Some("en".into()),
            confidence: Some(0.95),
            duration: Some(2.5),
            segments: None,
            words: None,
            utterances: None,
            metadata: None,
        };
        assert_eq!(tr.text, "hello world");
    }

    #[test]
    fn test_streaming_transcription_chunk() {
        let chunk = StreamingTranscriptionChunk {
            text: "hello".into(),
            is_final: false,
            confidence: None,
            start_time: Some(0.0),
            end_time: None,
            speaker_id: None,
            words: None,
        };
        assert!(!chunk.is_final);
    }

    #[test]
    fn test_transcription_word() {
        let word = TranscriptionWord {
            word: "hello".into(),
            start: 0.0,
            end: 0.5,
            confidence: Some(0.99),
            speaker: Some(1),
        };
        assert_eq!(word.word, "hello");
    }

    // === Display / Error Tests ===
    #[test]
    fn test_error_display() {
        let err = AiError::ApiKeyMissing {
            provider: "test".into(),
            env_var: "TEST_KEY".into(),
        };
        let msg = format!("{}", err);
        assert!(msg.contains("test"));
        assert!(msg.contains("TEST_KEY"));
    }

    #[test]
    fn test_provider_not_found_display() {
        let err = AiError::ProviderNotFound {
            provider: "foobar".into(),
            available: "openai, anthropic".into(),
        };
        let msg = format!("{}", err);
        assert!(msg.contains("foobar"));
    }

    #[test]
    fn test_invalid_model_format() {
        let err = AiError::InvalidModelFormat {
            model: "bad".into(),
        };
        let msg = format!("{}", err);
        assert!(msg.contains("bad"));
    }

    // === Provider / Factory Tests ===
    #[test]
    fn test_create_provider_invalid() {
        let result = ProviderFactory::create_provider("nonexistent", ProviderConfig::default());
        assert!(result.is_err());
        match result {
            Err(AiError::ProviderNotFound { .. }) => {}
            _ => panic!("Expected ProviderNotFound"),
        }
    }

    #[test]
    fn test_create_deepgram_from_provider_factory() {
        // Deepgram should error via the Provider path (it's audio-only)
        let mut config = ProviderConfig::default();
        config.api_key = Some("test-key".into());
        let result = ProviderFactory::create_provider("deepgram", config);
        assert!(result.is_err());
    }

    #[test]
    fn test_provider_config_default() {
        let config = ProviderConfig::default();
        assert!(config.api_key.is_none());
        assert!(config.base_url.is_none());
        assert!(config.extra_headers.is_empty());
    }

    #[test]
    fn test_supported_providers_contains_all() {
        let providers = Client::supported_providers();
        for name in &[
            "openai",
            "anthropic",
            "gemini",
            "cohere",
            "mistral",
            "deepgram",
            "aws-bedrock",
            "deepseek",
            "groq",
        ] {
            assert!(providers.contains(name), "Missing provider: {}", name);
        }
    }

    #[test]
    fn test_provider_env_map_structure() {
        for (key, _env_var) in providers::PROVIDER_ENV_MAP {
            assert!(!key.is_empty());
            // Keys should be unique
        }
    }

    #[test]
    fn test_provider_base_urls() {
        let urls: Vec<&str> = providers::PROVIDER_BASE_URLS
            .iter()
            .map(|(k, _)| *k)
            .collect();
        assert!(urls.contains(&"openai"));
        assert!(urls.contains(&"cohere"));
        assert!(urls.contains(&"mistral"));
    }

    // === Trace Event Tests ===
    #[test]
    fn test_trace_event_new() {
        use crate::tracing::TraceEvent;
        let event = TraceEvent::new(
            "llm_call",
            "trace-1",
            "agent-1",
            serde_json::json!({"model": "gpt-4"}),
        );
        assert_eq!(event.event_type, "llm_call");
        assert_eq!(event.trace_id, "trace-1");
        assert_eq!(event.agent_name, "agent-1");
        assert!(event.timestamp > 0);
    }

    #[test]
    fn test_trace_event_serialization() {
        use crate::tracing::TraceEvent;
        let event = TraceEvent::new("test", "t1", "ag", serde_json::json!({}));
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("test"));
        assert!(json.contains("t1"));
    }

    // === Trace Sink Tests ===
    #[tokio::test]
    async fn test_in_memory_trace_sink() {
        use crate::tracing::sinks::TraceSink;
        use crate::tracing::InMemoryTraceSink;
        use crate::tracing::TraceEvent;

        let sink = InMemoryTraceSink::new();
        let event = TraceEvent::new("test", "t1", "agent", serde_json::json!({"key": "val"}));
        sink.emit(event.clone()).await.unwrap();

        let events = sink.events().await;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event_type, "test");
        assert_eq!(events[0].trace_id, "t1");
    }

    #[tokio::test]
    async fn test_trace_sink_multiple_events() {
        use crate::tracing::sinks::TraceSink;
        use crate::tracing::InMemoryTraceSink;
        use crate::tracing::TraceEvent;

        let sink = InMemoryTraceSink::new();
        for i in 0..5 {
            let event = TraceEvent::new(&format!("evt_{}", i), "t1", "ag", serde_json::json!({}));
            sink.emit(event).await.unwrap();
        }
        assert_eq!(sink.events().await.len(), 5);
    }

    #[tokio::test]
    async fn test_console_trace_sink_flush() {
        use crate::tracing::sinks::TraceSink;
        use crate::tracing::ConsoleTraceSink;
        let sink = ConsoleTraceSink;
        let event = crate::tracing::TraceEvent::new("test", "t1", "ag", serde_json::json!({}));
        sink.emit(event).await.unwrap();
        sink.flush().await.unwrap();
    }

    // === InMemoryTraceStore Tests ===
    #[tokio::test]
    async fn test_in_memory_trace_store() {
        use crate::tracing::store::TraceStore;
        use crate::tracing::InMemoryTraceStore;
        use crate::tracing::TraceEvent;

        let store = InMemoryTraceStore::new();
        let event = TraceEvent::new("evt1", "t1", "ag", serde_json::json!({}));
        store.save(event.clone()).await.unwrap();

        let results = store.query("t1").await.unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].event_type, "evt1");

        let traces = store.list_traces().await.unwrap();
        assert_eq!(traces.len(), 1);
        assert_eq!(traces[0], "t1");
    }

    // === Image / Video Provider Tests ===
    #[test]
    fn test_default_media_models() {
        assert_eq!(
            crate::providers::default_media_model("image"),
            "agnes-image-2.1-flash"
        );
        assert_eq!(
            crate::providers::default_media_model("video"),
            "agnes-video-2.5-flash"
        );
        assert_eq!(
            crate::providers::default_media_model("other"),
            "agnes-2.5-flash"
        );

        #[test]
        fn test_default_model_modelscope() {
            assert_eq!(
                crate::providers::default_model("modelscope"),
                "XingChen-AGI/Xing4.0-29B-A4B"
            );
        }
    }

    #[test]
    fn test_create_image_provider() {
        let mut config = crate::provider::ProviderConfig::default();
        config.api_key = Some("sk-test".into());
        let p = crate::providers::create_image_provider("agnes", config.clone()).unwrap();
        assert_eq!(p.name(), "agnes");
        assert!(crate::providers::create_image_provider("openai", config).is_err());
    }

    #[test]
    fn test_create_video_provider() {
        let mut config = crate::provider::ProviderConfig::default();
        config.api_key = Some("sk-test".into());
        let p = crate::providers::create_video_provider("agnes", config.clone()).unwrap();
        assert_eq!(p.name(), "agnes");
        assert!(crate::providers::create_video_provider("openai", config).is_err());
    }

    #[test]
    fn test_image_result_serialization() {
        let r = crate::message::ImageResult {
            url: Some("https://x/a.png".into()),
            b64_json: None,
            task_id: Some("t1".into()),
        };
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("https://x/a.png"));
        assert!(json.contains("t1"));
    }

    #[test]
    fn test_video_result_serialization() {
        let r = crate::message::VideoResult {
            video_id: Some("v1".into()),
            status: Some("queued".into()),
            url: None,
        };
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("v1"));
        assert!(json.contains("queued"));
    }
}
