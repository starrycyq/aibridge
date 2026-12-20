use std::sync::Arc;

use crate::agents::artifact_store::ArtifactStore;
use crate::agents::context::{set_active_run_context, ActiveRunContext};
use crate::client::Client;
use crate::error::{AiError, Result};
use crate::message::*;
use crate::provider::Provider;
use crate::tools::{ToolPolicy, Tools};

use crate::agents::state_store::StateStore;
use crate::agents::types::*;
use crate::agents::utils;

/// 估算 messages 的 token 数（粗略：字符数 / 4）
fn estimate_tokens(messages: &[ChatMessage]) -> usize {
    messages
        .iter()
        .map(|m| {
            let content_len = m.content.as_ref().map(|c| c.len()).unwrap_or(0);
            let tool_calls_len = m
                .tool_calls
                .as_ref()
                .map(|tc| {
                    tc.iter()
                        .map(|t| t.function.name.len() + t.function.arguments.len())
                        .sum::<usize>()
                })
                .unwrap_or(0);
            (content_len + tool_calls_len) / 4
        })
        .sum()
}

/// 压缩 messages：保留 system + 首条 user + 最近 KEEP_RECENT 条，中间折叠成摘要。
/// 超过 COMPRESS_THRESHOLD_TOKENS 才触发。
const COMPRESS_THRESHOLD_TOKENS: usize = 4000;
const KEEP_RECENT: usize = 8;

fn compress_messages(messages: &mut Vec<ChatMessage>) {
    if estimate_tokens(messages) < COMPRESS_THRESHOLD_TOKENS {
        return;
    }

    // 找 system 消息和首条 user 消息
    let system_idx = messages.iter().position(|m| m.role == "system");
    let first_user_idx = messages.iter().position(|m| m.role == "user");

    let keep_from = if messages.len() > KEEP_RECENT {
        messages.len() - KEEP_RECENT
    } else {
        return; // 消息太少不压缩
    };

    // 收集被折叠的消息摘要
    let folded: Vec<String> = (0..keep_from)
        .filter(|&i| {
            // 保留 system 和首条 user
            if Some(i) == system_idx || Some(i) == first_user_idx {
                return false;
            }
            true
        })
        .map(|i| {
            let m = &messages[i];
            match m.role.as_str() {
                "assistant" => format!("Assistant: {}", m.content.as_deref().unwrap_or("")),
                "tool" => format!("Tool result: {}", m.content.as_deref().unwrap_or("")),
                _ => format!("{}: {}", m.role, m.content.as_deref().unwrap_or("")),
            }
        })
        .collect();

    // 重建：system + 首条 user + 折叠摘要 + 最近 KEEP_RECENT 条
    let mut new_messages = Vec::new();
    if let Some(si) = system_idx {
        new_messages.push(messages[si].clone());
    }
    if let Some(fu) = first_user_idx {
        new_messages.push(messages[fu].clone());
    }
    if !folded.is_empty() {
        let summary = folded.join("\n");
        // 截断摘要长度，避免摘要本身太长
        let truncated = if summary.len() > 2000 {
            format!("{}...", &summary[..2000])
        } else {
            summary
        };
        new_messages.push(ChatMessage::system(&format!(
            "[Earlier conversation summary]\n{}",
            truncated
        )));
    }
    for m in messages[keep_from..].iter() {
        new_messages.push(m.clone());
    }

    *messages = new_messages;
}

pub struct Runner;

impl Runner {
    pub async fn run(
        agent: Agent,
        input: &str,
        client: Option<&mut Client>,
        max_turns: Option<i32>,
        tools: Option<&Tools>,
        _tool_policy: Option<&dyn ToolPolicy>,
        state_store: Option<Arc<dyn StateStore>>,
        _artifact_store: Option<Arc<dyn ArtifactStore>>,
        thread_id: Option<&str>,
    ) -> Result<RunResult> {
        let max_turns = max_turns.unwrap_or(5);
        let thread_id = thread_id.unwrap_or("default");
        let mut messages = utils::build_input_messages(&agent.instructions, input);

        let ctx = ActiveRunContext {
            client: None,
            agent_name: agent.name.clone(),
            run_name: Some(agent.name.clone()),
            trace_id: Some(utils::new_id()),
            parent_run_id: None,
            group_id: None,
            tags: vec![],
            metadata: serde_json::Value::Null,
            tool_policy: None,
            trace_sinks: None,
            artifact_store: None,
            state_store: None,
        };
        set_active_run_context(ctx);

        let mut provider: Option<Box<dyn Provider>> = None;
        let provider_key = agent.model.splitn(2, ':').next().unwrap_or("openai");
        let model_name = agent.model.splitn(2, ':').nth(1).unwrap_or(&agent.model);

        if let Some(ref client) = client {
            provider = Some(client.get_provider(provider_key).await?);
        }

        let mut intermediate_responses = Vec::new();
        let mut tool_events = Vec::new();
        let tool_policy_events = Vec::new();

        for _turn in 0..max_turns {
            compress_messages(&mut messages);

            let provider = provider
                .as_ref()
                .ok_or_else(|| AiError::Agent("No provider configured".into()))?;

            let tool_specs: Vec<Tool> = tools.map(|t| t.to_openai_tools()).unwrap_or_default();

            let response = provider
                .chat_completions_create(model_name, &messages, &tool_specs, None, None, None)
                .await?;

            intermediate_responses.push(response.clone());

            let choice = response.choices.into_iter().next();
            if let Some(choice) = choice {
                messages.push(choice.message.clone());

                if let Some(tool_calls) = &choice.message.tool_calls {
                    if tool_calls.is_empty() {
                        break;
                    }

                    if let Some(tools) = tools {
                        for tc in tool_calls {
                            let result = tools.execute_async(tc).await;
                            match result {
                                Ok((_, msg)) => {
                                    tool_events.push(serde_json::json!({
                                        "type": "tool_call",
                                        "tool_name": tc.function.name,
                                        "status": "success"
                                    }));
                                    messages.push(msg);
                                }
                                Err(e) => {
                                    tool_events.push(serde_json::json!({
                                        "type": "tool_call",
                                        "tool_name": tc.function.name,
                                        "status": "failed",
                                        "error": e.to_string()
                                    }));
                                    messages.push(ChatMessage::tool_result(
                                        &tc.id,
                                        &format!(r#"{{"error":"{}"}}"#, e),
                                    ));
                                }
                            }
                        }
                    }
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        let final_output = utils::extract_final_output(&messages);

        if let Some(state_store) = state_store {
            let state = RunState {
                thread_id: thread_id.into(),
                agent_name: agent.name.clone(),
                messages: messages.clone(),
                metadata: std::collections::HashMap::new(),
                status: RunStatus::Completed,
                run_id: Some(utils::new_id()),
                created_at: utils::now(),
                updated_at: utils::now(),
            };
            let data = serde_json::to_vec(&state)?;
            state_store.save(thread_id, &agent.name, data).await?;
        }

        Ok(RunResult {
            final_output,
            messages,
            intermediate_responses,
            tool_events,
            tool_policy_events,
            run_id: Some(utils::new_id()),
        })
    }

    pub async fn run_with_state(
        agent: Agent,
        input: &str,
        client: Option<&mut Client>,
        max_turns: Option<i32>,
        tools: Option<&Tools>,
        _tool_policy: Option<&dyn ToolPolicy>,
        state_store: Option<Arc<dyn StateStore>>,
        _artifact_store: Option<Arc<dyn ArtifactStore>>,
        thread_id: &str,
    ) -> Result<RunResult> {
        let mut messages = if let Some(ref store) = state_store {
            if let Some((_, data)) = store.load(thread_id).await? {
                let state: RunState = serde_json::from_slice(&data)?;
                state.messages
            } else {
                utils::build_input_messages(&agent.instructions, input)
            }
        } else {
            utils::build_input_messages(&agent.instructions, input)
        };

        messages.push(ChatMessage::user(input));

        let max_turns = max_turns.unwrap_or(5);

        let mut provider: Option<Box<dyn Provider>> = None;
        let provider_key = agent.model.splitn(2, ':').next().unwrap_or("openai");
        let model_name = agent.model.splitn(2, ':').nth(1).unwrap_or(&agent.model);

        if let Some(ref client) = client {
            provider = Some(client.get_provider(provider_key).await?);
        }

        let mut intermediate_responses = Vec::new();
        let tool_events = Vec::new();
        let tool_policy_events = Vec::new();

        for _ in 0..max_turns {
            compress_messages(&mut messages);

            let provider = provider
                .as_ref()
                .ok_or_else(|| AiError::Agent("No provider configured".into()))?;

            let tool_specs: Vec<Tool> = tools.map(|t| t.to_openai_tools()).unwrap_or_default();

            let response = provider
                .chat_completions_create(model_name, &messages, &tool_specs, None, None, None)
                .await?;

            intermediate_responses.push(response.clone());

            let choice = response.choices.into_iter().next();
            if let Some(choice) = choice {
                messages.push(choice.message.clone());

                if let Some(tool_calls) = &choice.message.tool_calls {
                    if tool_calls.is_empty() {
                        break;
                    }

                    if let Some(tools) = tools {
                        for tc in tool_calls {
                            let result = tools.execute_async(tc).await;
                            match result {
                                Ok((_, msg)) => {
                                    messages.push(msg);
                                }
                                Err(e) => {
                                    messages.push(ChatMessage::tool_result(
                                        &tc.id,
                                        &format!(r#"{{"error":"{}"}}"#, e),
                                    ));
                                }
                            }
                        }
                    }
                } else {
                    break;
                }
            } else {
                break;
            }

            if let Some(ref store) = state_store {
                let state = RunState {
                    thread_id: thread_id.into(),
                    agent_name: agent.name.clone(),
                    messages: messages.clone(),
                    metadata: std::collections::HashMap::new(),
                    status: RunStatus::Running,
                    run_id: None,
                    created_at: utils::now(),
                    updated_at: utils::now(),
                };
                let data = serde_json::to_vec(&state)?;
                store.save(thread_id, &agent.name, data).await?;
            }
        }

        let final_output = utils::extract_final_output(&messages);

        if let Some(ref store) = state_store {
            let state = RunState {
                thread_id: thread_id.into(),
                agent_name: agent.name.clone(),
                messages: messages.clone(),
                metadata: std::collections::HashMap::new(),
                status: RunStatus::Completed,
                run_id: Some(utils::new_id()),
                created_at: utils::now(),
                updated_at: utils::now(),
            };
            let data = serde_json::to_vec(&state)?;
            store.save(thread_id, &agent.name, data).await?;
        }

        Ok(RunResult {
            final_output,
            messages,
            intermediate_responses,
            tool_events,
            tool_policy_events,
            run_id: Some(utils::new_id()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compress_messages_short_no_compress() {
        let mut messages = vec![
            ChatMessage::system("You are a helpful assistant."),
            ChatMessage::user("Say hello."),
            ChatMessage::assistant("Hello!"),
        ];
        compress_messages(&mut messages);
        // 太短不压缩，消息数量不变
        assert_eq!(messages.len(), 3);
    }

    #[test]
    fn test_compress_messages_long_compresses() {
        let mut messages = Vec::new();
        messages.push(ChatMessage::system("You are a helpful assistant."));
        messages.push(ChatMessage::user("Do a complex task with many steps."));
        // 堆 30 条长消息触发压缩（每条足够长以超过 4000 token 阈值）
        let long_text = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore et dolore magna aliqua ut enim ad minim veniam quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla pariatur excepteur sint occaecat cupidatat non proident sunt in culpa qui officia deserunt mollit anim id est laborum ";
        for i in 0..30 {
            messages.push(ChatMessage::assistant(&format!(
                "Assistant response number {} with long text: {}",
                i,
                long_text.repeat(3)
            )));
            messages.push(ChatMessage::tool_result(
                &format!("tc_{}", i),
                &format!(
                    "Tool result for step {} with output data: {}",
                    i,
                    long_text.repeat(2)
                ),
            ));
        }
        let original_len = messages.len();
        compress_messages(&mut messages);
        // 压缩后消息应该变少
        assert!(messages.len() < original_len);
        // system 和首条 user 保留
        assert!(messages.iter().any(|m| m.role == "system"));
        assert!(messages.iter().any(|m| m.role == "user"));
        // 摘要存在
        assert!(messages.iter().any(|m| m.role == "system"
            && m.content
                .as_deref()
                .unwrap()
                .contains("[Earlier conversation summary]")));
    }

    #[test]
    fn test_estimate_tokens() {
        let messages = vec![ChatMessage::system("short"), ChatMessage::user("short")];
        assert_eq!(estimate_tokens(&messages), 2); // (4+4)/4 = 2
    }
}
