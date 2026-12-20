pub mod agents;
pub mod client;
pub mod error;
pub mod identifier;
pub mod message;
pub mod provider;
pub mod providers;
pub mod toolkits;
pub mod tools;
pub mod tracing;

pub use client::{Client, ClientBuilder, ClientMode, DaemonEndpoint};
pub use error::{AiError, Result};
pub use message::*;
pub use provider::{
    AudioProvider, ImageProvider, Provider, ProviderConfig, ProviderFactory, VideoProvider,
};
pub use tools::Tools;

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

    // === Tools Tests ===
    #[test]
    fn test_tools_register_and_list() {
        let mut tools = Tools::new();
        assert!(tools.list().is_empty());

        tools.register_sync(
            "test_tool",
            "A test tool",
            serde_json::json!({"type": "object", "properties": {}}),
            |_| Ok(serde_json::Value::String("done".into())),
        );

        let list = tools.list();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0], "test_tool");
    }

    #[test]
    fn test_tools_execute() {
        let mut tools = Tools::new();
        tools.register_sync(
            "echo",
            "Echo input",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "message": {"type": "string"}
                },
                "required": ["message"]
            }),
            |args| {
                let msg = args.get("message").and_then(|v| v.as_str()).unwrap_or("");
                Ok(serde_json::Value::String(format!("Echo: {}", msg)))
            },
        );

        let tcs = vec![ToolCall {
            id: "c1".into(),
            call_type: "function".into(),
            function: Function {
                name: "echo".into(),
                arguments: r#"{"message":"hello"}"#.into(),
            },
        }];

        let results = tools.execute(&tcs);
        assert_eq!(results.len(), 1);
        let (val, msg) = results[0].as_ref().unwrap();
        assert_eq!(*val, serde_json::Value::String("Echo: hello".into()));
        assert_eq!(msg.role, "tool");
    }

    #[test]
    fn test_tools_execute_unknown() {
        let tools = Tools::new();
        let tcs = vec![ToolCall {
            id: "c1".into(),
            call_type: "function".into(),
            function: Function {
                name: "nonexistent".into(),
                arguments: "{}".into(),
            },
        }];
        let results = tools.execute(&tcs);
        assert!(results[0].is_err());
    }

    #[test]
    fn test_tools_execute_async_tool_from_sync() {
        let mut tools = Tools::new();
        tools.register_async(
            "async_tool",
            "Async tool",
            serde_json::json!({"type": "object", "properties": {}}),
            |_| Box::pin(async { Ok(serde_json::Value::String("async done".into())) }),
        );

        let tcs = vec![ToolCall {
            id: "c1".into(),
            call_type: "function".into(),
            function: Function {
                name: "async_tool".into(),
                arguments: "{}".into(),
            },
        }];

        // Sync execute should fail for async tools
        let results = tools.execute(&tcs);
        assert!(results[0].is_err());
    }

    #[tokio::test]
    async fn test_tools_execute_async() {
        let mut tools = Tools::new();
        tools.register_async(
            "async_tool",
            "Async tool",
            serde_json::json!({"type": "object", "properties": {}}),
            |_| Box::pin(async { Ok(serde_json::Value::String("async done".into())) }),
        );

        let tc = ToolCall {
            id: "c1".into(),
            call_type: "function".into(),
            function: Function {
                name: "async_tool".into(),
                arguments: "{}".into(),
            },
        };

        let (val, msg) = tools.execute_async(&tc).await.unwrap();
        assert_eq!(val, serde_json::Value::String("async done".into()));
        assert_eq!(msg.role, "tool");
    }

    #[test]
    fn test_tools_to_openai_tools() {
        let mut tools = Tools::new();
        tools.register_sync(
            "tool_a",
            "Tool A",
            serde_json::json!({"type": "object", "properties": {}}),
            |_| Ok(serde_json::Value::Null),
        );
        let oai = tools.to_openai_tools();
        assert_eq!(oai.len(), 1);
        assert_eq!(oai[0].function.name, "tool_a");
        assert_eq!(oai[0].tool_type, "function");
    }

    #[test]
    fn test_tools_default() {
        let tools: Tools = Default::default();
        assert!(tools.list().is_empty());
    }

    #[test]
    fn test_tools_get() {
        let mut tools = Tools::new();
        tools.register_sync("my_tool", "desc", serde_json::json!({}), |_| {
            Ok(serde_json::Value::Null)
        });
        let def = tools.get("my_tool");
        assert!(def.is_some());
        assert_eq!(def.unwrap().name, "my_tool");

        assert!(tools.get("nope").is_none());
    }

    #[test]
    fn test_tools_execute_with_policy_allowed() {
        let mut tools = Tools::new();
        tools.register_sync("safe_tool", "Safe", serde_json::json!({}), |_| {
            Ok(serde_json::json!({"ok": true}))
        });

        let policy = crate::tools::AllowAllPolicy;
        let tcs = vec![ToolCall {
            id: "c1".into(),
            call_type: "function".into(),
            function: Function {
                name: "safe_tool".into(),
                arguments: "{}".into(),
            },
        }];

        let results = tools.execute_tool_with_policy(&tcs, Some(&policy), None);
        assert!(results[0].is_ok());
    }

    #[test]
    fn test_tools_execute_with_policy_denied() {
        let mut tools = Tools::new();
        tools.register_sync("unsafe_tool", "Unsafe", serde_json::json!({}), |_| {
            Ok(serde_json::json!({"done": true}))
        });

        let policy = crate::tools::DenyAllPolicy;
        let tcs = vec![ToolCall {
            id: "c1".into(),
            call_type: "function".into(),
            function: Function {
                name: "unsafe_tool".into(),
                arguments: "{}".into(),
            },
        }];

        let results = tools.execute_tool_with_policy(&tcs, Some(&policy), None);
        assert!(results[0].is_ok());
        // Result should contain the denial message
        if let Ok((val, _)) = &results[0] {
            let s = val.as_str().unwrap_or("");
            assert!(s.contains("denied"), "Expected denial message, got: {}", s);
        } else {
            panic!("Expected Ok with denial message");
        }
    }

    // === Agent Types Tests ===
    #[test]
    fn test_agent_new() {
        let agent = crate::agents::Agent::new("test-agent", "openai:gpt-4", "You are helpful");
        assert_eq!(agent.name, "test-agent");
        assert_eq!(agent.model, "openai:gpt-4");
        assert_eq!(agent.instructions, "You are helpful");
        assert!(agent.tools.is_empty());
    }

    #[test]
    fn test_agent_with_tools() {
        let agent = crate::agents::Agent::new("a", "m", "i")
            .with_tools(vec!["read_file".into(), "write_file".into()]);
        assert_eq!(agent.tools.len(), 2);
        assert_eq!(agent.tools[0], "read_file");
    }

    #[test]
    fn test_run_state_serialization() {
        let state = crate::agents::RunState {
            thread_id: "t1".into(),
            agent_name: "a1".into(),
            messages: vec![ChatMessage::user("hi")],
            metadata: [("k".into(), "v".into())].into(),
            status: crate::agents::RunStatus::Completed,
            run_id: Some("r1".into()),
            created_at: 100,
            updated_at: 101,
        };
        let json = serde_json::to_string(&state).unwrap();
        assert!(json.contains("t1"));
        assert!(json.contains("Completed"));
    }

    #[test]
    fn test_run_status_variants() {
        use crate::agents::RunStatus;
        match RunStatus::Pending {
            RunStatus::Pending => {}
            _ => panic!("Expected Pending"),
        }
        match RunStatus::Running {
            RunStatus::Running => {}
            _ => panic!("Expected Running"),
        }
        match RunStatus::Failed {
            RunStatus::Failed => {}
            _ => panic!("Expected Failed"),
        }
    }

    #[test]
    fn test_run_result_construction() {
        let result = crate::agents::RunResult {
            final_output: Some("done".into()),
            messages: vec![],
            intermediate_responses: vec![],
            tool_events: vec![],
            tool_policy_events: vec![],
            run_id: Some("run-1".into()),
        };
        assert_eq!(result.final_output, Some("done".into()));
    }

    #[test]
    fn test_stored_run_state() {
        let s = crate::agents::StoredRunState {
            thread_id: "t1".into(),
            agent_name: "a1".into(),
            state: vec![1, 2, 3],
        };
        assert_eq!(s.state.len(), 3);
    }

    // === State Store Tests ===
    #[tokio::test]
    async fn test_in_memory_state_store() {
        use crate::agents::state_store::StateStore;
        use crate::agents::InMemoryStateStore;
        let store = InMemoryStateStore::new();

        // Initially empty
        let list = store.list().await.unwrap();
        assert!(list.is_empty());

        // Save
        store
            .save("thread-1", "agent-1", b"state-data".to_vec())
            .await
            .unwrap();

        // Load
        let loaded = store.load("thread-1").await.unwrap();
        assert!(loaded.is_some());
        assert_eq!(loaded.as_ref().unwrap().0, "agent-1");
        assert_eq!(loaded.unwrap().1, b"state-data");

        // List
        let list = store.list().await.unwrap();
        assert_eq!(list.len(), 1);
        assert!(list.contains(&"thread-1".to_string()));

        // Delete
        store.delete("thread-1").await.unwrap();
        let loaded = store.load("thread-1").await.unwrap();
        assert!(loaded.is_none());
    }

    #[tokio::test]
    async fn test_state_store_overwrite() {
        use crate::agents::state_store::StateStore;
        use crate::agents::InMemoryStateStore;
        let store = InMemoryStateStore::new();

        store.save("t1", "a1", b"v1".to_vec()).await.unwrap();
        store.save("t1", "a2", b"v2".to_vec()).await.unwrap();

        let loaded = store.load("t1").await.unwrap().unwrap();
        assert_eq!(loaded.1, b"v2");
        assert_eq!(loaded.0, "a2");
    }

    // === Artifact Store Tests ===
    #[tokio::test]
    async fn test_in_memory_artifact_store() {
        use crate::agents::artifact_store::ArtifactStore;
        use crate::agents::Artifact;
        use crate::agents::InMemoryArtifactStore;

        let store = InMemoryArtifactStore::new();

        let artifact = Artifact {
            id: "art-1".into(),
            name: "test.txt".into(),
            content_type: "text/plain".into(),
            data: b"content".to_vec(),
            metadata: [("author".into(), "me".into())].into(),
        };

        store.save(artifact.clone()).await.unwrap();

        // Get
        let loaded = store.get("art-1").await.unwrap().unwrap();
        assert_eq!(loaded.name, "test.txt");
        assert_eq!(loaded.data, b"content");

        // List
        let list = store.list().await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "test.txt");

        // Delete
        store.delete("art-1").await.unwrap();
        assert!(store.get("art-1").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn test_artifact_store_get_nonexistent() {
        use crate::agents::artifact_store::ArtifactStore;
        use crate::agents::InMemoryArtifactStore;
        let store = InMemoryArtifactStore::new();
        let result = store.get("nonexistent").await.unwrap();
        assert!(result.is_none());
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

    // === Policy Tests ===
    #[test]
    fn test_allow_all_policy() {
        use crate::tools::{AllowAllPolicy, ToolPolicy, ToolPolicyContext};
        let policy = AllowAllPolicy;
        let ctx = ToolPolicyContext {
            agent_name: "ag".into(),
            tool_name: "tool".into(),
            arguments: serde_json::json!({}),
            run_name: None,
            trace_id: None,
            group_id: None,
            tags: vec![],
            metadata: serde_json::json!({}),
        };
        let decision = policy.evaluate(&ctx);
        assert!(decision.allowed);
        assert!(decision.reason.is_none());
    }

    #[test]
    fn test_deny_all_policy() {
        use crate::tools::{DenyAllPolicy, ToolPolicy, ToolPolicyContext};
        let policy = DenyAllPolicy;
        let ctx = ToolPolicyContext {
            agent_name: "ag".into(),
            tool_name: "tool".into(),
            arguments: serde_json::json!({}),
            run_name: None,
            trace_id: None,
            group_id: None,
            tags: vec![],
            metadata: serde_json::json!({}),
        };
        let decision = policy.evaluate(&ctx);
        assert!(!decision.allowed);
        assert!(decision.reason.is_some());
    }

    // === Agents Policy Tests ===
    #[test]
    fn test_agent_allow_all_policy() {
        use crate::agents::policies::{AllowAllToolPolicy, ToolPolicy, ToolPolicyContext};

        let policy = AllowAllToolPolicy;
        let ctx = ToolPolicyContext {
            agent_name: "ag".into(),
            tool_name: "tool".into(),
            arguments: serde_json::json!({}),
            run_name: None,
            trace_id: None,
            group_id: None,
            tags: vec![],
            metadata: serde_json::json!({}),
            messages: vec![],
        };
        let decision = policy.evaluate(&ctx);
        assert!(decision.allowed);
    }

    #[test]
    fn test_agent_deny_all_policy() {
        use crate::agents::policies::{DenyAllToolPolicy, ToolPolicy, ToolPolicyContext};

        let policy = DenyAllToolPolicy;
        let ctx = ToolPolicyContext {
            agent_name: "ag".into(),
            tool_name: "tool".into(),
            arguments: serde_json::json!({}),
            run_name: None,
            trace_id: None,
            group_id: None,
            tags: vec![],
            metadata: serde_json::json!({}),
            messages: vec![],
        };
        let decision = policy.evaluate(&ctx);
        assert!(!decision.allowed);
    }

    #[test]
    fn test_require_approval_policy() {
        use crate::agents::policies::{RequireApprovalPolicy, ToolPolicy, ToolPolicyContext};

        let policy = RequireApprovalPolicy;
        let ctx = ToolPolicyContext {
            agent_name: "ag".into(),
            tool_name: "dangerous_tool".into(),
            arguments: serde_json::json!({}),
            run_name: None,
            trace_id: None,
            group_id: None,
            tags: vec![],
            metadata: serde_json::json!({}),
            messages: vec![],
        };
        let decision = policy.evaluate(&ctx);
        assert!(!decision.allowed);
        assert!(decision
            .reason
            .unwrap_or_default()
            .contains("manual approval"));
    }

    // === Agent Utils Tests ===
    #[test]
    fn test_utils_new_id() {
        let id = crate::agents::utils::new_id();
        assert!(!id.is_empty());
        // UUID v4 format
        assert_eq!(id.len(), 36);
    }

    #[test]
    fn test_utils_now() {
        let ts = crate::agents::utils::now();
        assert!(ts > 0);
    }

    #[test]
    fn test_utils_build_input_messages() {
        let msgs = crate::agents::utils::build_input_messages("Be helpful", "Hello");
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].role, "system");
        assert_eq!(msgs[0].content, Some("Be helpful".into()));
        assert_eq!(msgs[1].role, "user");
        assert_eq!(msgs[1].content, Some("Hello".into()));
    }

    #[test]
    fn test_utils_extract_final_message() {
        let msgs = vec![
            ChatMessage::system("sys"),
            ChatMessage::user("hi"),
            ChatMessage::assistant("hello there"),
        ];
        let result = crate::agents::utils::extract_final_message(&msgs);
        assert!(result.is_some());
        assert_eq!(result.unwrap().content.as_deref(), Some("hello there"));
    }

    #[test]
    fn test_utils_extract_final_output() {
        let msgs = vec![
            ChatMessage::user("hi"),
            ChatMessage::assistant("final answer"),
        ];
        let output = crate::agents::utils::extract_final_output(&msgs);
        assert_eq!(output, Some("final answer".into()));
    }

    #[test]
    fn test_utils_extract_final_output_none() {
        let msgs = vec![ChatMessage::user("hi")];
        let output = crate::agents::utils::extract_final_output(&msgs);
        assert!(output.is_none());
    }

    #[test]
    fn test_utils_extract_response_messages() {
        let msgs = vec![
            ChatMessage::system("sys"),
            ChatMessage::user("hi"),
            ChatMessage::assistant("resp"),
            ChatMessage::tool_result("c1", "result"),
        ];
        let resp = crate::agents::utils::extract_response_messages(&msgs);
        assert_eq!(resp.len(), 2);
    }

    #[test]
    fn test_utils_merge_tags() {
        let tags = crate::agents::utils::merge_tags(
            vec!["a".into(), "b".into()],
            vec!["b".into(), "c".into()],
        );
        assert_eq!(tags, vec!["a", "b", "c"]);
    }

    // === ActiveRunContext Tests ===
    #[test]
    fn test_active_run_context_new() {
        use crate::agents::ActiveRunContext;
        let ctx = ActiveRunContext::new("agent-1");
        assert_eq!(ctx.agent_name, "agent-1");
        assert!(ctx.client.is_none());
        assert!(ctx.trace_id.is_none());
    }

    #[test]
    fn test_active_run_context_set_and_get() {
        use crate::agents::{get_active_run_context, set_active_run_context, ActiveRunContext};
        let ctx = ActiveRunContext::new("test-agent");
        set_active_run_context(ctx);

        let retrieved = get_active_run_context();
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().agent_name, "test-agent");

        crate::agents::reset_active_run_context();
        assert!(get_active_run_context().is_none());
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
