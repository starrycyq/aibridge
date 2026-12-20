use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;

use crate::error::{AiError, Result};
use crate::message::{ChatMessage, FunctionSpec, Tool, ToolCall};

pub type ToolFn = Arc<dyn Fn(Value) -> Result<Value> + Send + Sync>;
pub type AsyncToolFn =
    Arc<dyn Fn(Value) -> futures::future::BoxFuture<'static, Result<Value>> + Send + Sync>;

pub enum ToolFunc {
    Sync(ToolFn),
    Async(AsyncToolFn),
}

pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub parameters: Value,
    pub func: ToolFunc,
}

pub struct ToolPolicyContext {
    pub agent_name: String,
    pub tool_name: String,
    pub arguments: Value,
    pub run_name: Option<String>,
    pub trace_id: Option<String>,
    pub group_id: Option<String>,
    pub tags: Vec<String>,
    pub metadata: Value,
}

pub struct ToolPolicyDecision {
    pub allowed: bool,
    pub reason: Option<String>,
    pub metadata: Value,
}

pub trait ToolPolicy: Send + Sync {
    fn evaluate(&self, ctx: &ToolPolicyContext) -> ToolPolicyDecision;
}

pub struct AllowAllPolicy;

impl ToolPolicy for AllowAllPolicy {
    fn evaluate(&self, _ctx: &ToolPolicyContext) -> ToolPolicyDecision {
        ToolPolicyDecision {
            allowed: true,
            reason: None,
            metadata: Value::Null,
        }
    }
}

pub struct DenyAllPolicy;

impl ToolPolicy for DenyAllPolicy {
    fn evaluate(&self, _ctx: &ToolPolicyContext) -> ToolPolicyDecision {
        ToolPolicyDecision {
            allowed: false,
            reason: Some("All tools denied by policy".into()),
            metadata: Value::Null,
        }
    }
}

pub struct Tools {
    registry: HashMap<String, ToolDefinition>,
}

impl Tools {
    pub fn new() -> Self {
        Self {
            registry: HashMap::new(),
        }
    }

    pub fn register(&mut self, def: ToolDefinition) {
        self.registry.insert(def.name.clone(), def);
    }

    pub fn register_sync<F>(&mut self, name: &str, description: &str, parameters: Value, func: F)
    where
        F: Fn(Value) -> Result<Value> + Send + Sync + 'static,
    {
        self.register(ToolDefinition {
            name: name.into(),
            description: description.into(),
            parameters,
            func: ToolFunc::Sync(Arc::new(func)),
        });
    }

    pub fn register_async<F>(&mut self, name: &str, description: &str, parameters: Value, func: F)
    where
        F: Fn(Value) -> futures::future::BoxFuture<'static, Result<Value>> + Send + Sync + 'static,
    {
        self.register(ToolDefinition {
            name: name.into(),
            description: description.into(),
            parameters,
            func: ToolFunc::Async(Arc::new(func)),
        });
    }

    pub fn get(&self, name: &str) -> Option<&ToolDefinition> {
        self.registry.get(name)
    }

    pub fn list(&self) -> Vec<&str> {
        self.registry.keys().map(|s| s.as_str()).collect()
    }

    pub fn to_openai_tools(&self) -> Vec<Tool> {
        self.registry
            .values()
            .map(|def| Tool {
                tool_type: "function".into(),
                function: FunctionSpec {
                    name: def.name.clone(),
                    description: def.description.clone(),
                    parameters: def.parameters.clone(),
                },
            })
            .collect()
    }

    pub fn execute(&self, tool_calls: &[ToolCall]) -> Vec<Result<(Value, ChatMessage)>> {
        let mut results = Vec::new();
        for tc in tool_calls {
            let result = self.execute_single(tc);
            results.push(result);
        }
        results
    }

    fn execute_single(&self, tc: &ToolCall) -> Result<(Value, ChatMessage)> {
        let def = self
            .registry
            .get(&tc.function.name)
            .ok_or_else(|| AiError::Tool(format!("Tool '{}' not found", tc.function.name)))?;

        let args: Value = serde_json::from_str(&tc.function.arguments).map_err(|e| {
            AiError::Tool(format!(
                "Invalid arguments for '{}': {}",
                tc.function.name, e
            ))
        })?;

        let result = match &def.func {
            ToolFunc::Sync(f) => f(args.clone())?,
            ToolFunc::Async(_) => {
                return Err(AiError::Tool("Use execute_async for async tools".into()))
            }
        };

        let content = serde_json::to_string(&result).unwrap_or_else(|_| result.to_string());

        let msg = ChatMessage::tool_result_named(&tc.id, &tc.function.name, &content);

        Ok((result, msg))
    }

    pub async fn execute_async(&self, tc: &ToolCall) -> Result<(Value, ChatMessage)> {
        let def = self
            .registry
            .get(&tc.function.name)
            .ok_or_else(|| AiError::Tool(format!("Tool '{}' not found", tc.function.name)))?;

        let args: Value = serde_json::from_str(&tc.function.arguments).map_err(|e| {
            AiError::Tool(format!(
                "Invalid arguments for '{}': {}",
                tc.function.name, e
            ))
        })?;

        let result = match &def.func {
            ToolFunc::Sync(f) => f(args.clone())?,
            ToolFunc::Async(f) => f(args.clone()).await?,
        };

        let content = serde_json::to_string(&result).unwrap_or_else(|_| result.to_string());

        let msg = ChatMessage::tool_result_named(&tc.id, &tc.function.name, &content);

        Ok((result, msg))
    }

    pub fn execute_tool_with_policy(
        &self,
        tool_calls: &[ToolCall],
        policy: Option<&dyn ToolPolicy>,
        policy_ctx: Option<&ToolPolicyContext>,
    ) -> Vec<Result<(Value, ChatMessage)>> {
        let mut results = Vec::new();
        for tc in tool_calls {
            if let Some(p) = policy {
                let ctx = policy_ctx
                    .map(|c| ToolPolicyContext {
                        tool_name: tc.function.name.clone(),
                        arguments: serde_json::from_str(&tc.function.arguments)
                            .unwrap_or(Value::Null),
                        ..ToolPolicyContext {
                            agent_name: c.agent_name.clone(),
                            tool_name: tc.function.name.clone(),
                            arguments: serde_json::from_str(&tc.function.arguments)
                                .unwrap_or(Value::Null),
                            run_name: c.run_name.clone(),
                            trace_id: c.trace_id.clone(),
                            group_id: c.group_id.clone(),
                            tags: c.tags.clone(),
                            metadata: c.metadata.clone(),
                        }
                    })
                    .unwrap_or(ToolPolicyContext {
                        agent_name: String::new(),
                        tool_name: tc.function.name.clone(),
                        arguments: serde_json::from_str(&tc.function.arguments)
                            .unwrap_or(Value::Null),
                        run_name: None,
                        trace_id: None,
                        group_id: None,
                        tags: vec![],
                        metadata: Value::Null,
                    });

                let decision = p.evaluate(&ctx);
                if !decision.allowed {
                    let reason = decision.reason.unwrap_or_else(|| "Denied by policy".into());
                    let result = Value::String(format!("Tool call denied: {}", reason));
                    let msg =
                        ChatMessage::tool_result(&tc.id, &format!(r#"{{"error":"{reason}"}}"#));
                    results.push(Ok((result, msg)));
                    continue;
                }
            }

            results.push(self.execute_single(tc));
        }
        results
    }
}

impl Default for Tools {
    fn default() -> Self {
        Self::new()
    }
}
