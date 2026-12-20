use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolPolicyContext {
    pub agent_name: String,
    pub tool_name: String,
    pub arguments: serde_json::Value,
    pub run_name: Option<String>,
    pub trace_id: Option<String>,
    pub group_id: Option<String>,
    pub tags: Vec<String>,
    pub metadata: serde_json::Value,
    pub messages: Vec<crate::message::ChatMessage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolPolicyDecision {
    pub allowed: bool,
    pub reason: Option<String>,
    pub metadata: serde_json::Value,
}

pub trait ToolPolicy: Send + Sync {
    fn evaluate(&self, ctx: &ToolPolicyContext) -> ToolPolicyDecision;
}

pub struct AllowAllToolPolicy;

impl ToolPolicy for AllowAllToolPolicy {
    fn evaluate(&self, _ctx: &ToolPolicyContext) -> ToolPolicyDecision {
        ToolPolicyDecision {
            allowed: true,
            reason: None,
            metadata: serde_json::Value::Null,
        }
    }
}

pub struct DenyAllToolPolicy;

impl ToolPolicy for DenyAllToolPolicy {
    fn evaluate(&self, _ctx: &ToolPolicyContext) -> ToolPolicyDecision {
        ToolPolicyDecision {
            allowed: false,
            reason: Some("All tool calls denied by policy".into()),
            metadata: serde_json::Value::Null,
        }
    }
}

pub struct RequireApprovalPolicy;

impl ToolPolicy for RequireApprovalPolicy {
    fn evaluate(&self, ctx: &ToolPolicyContext) -> ToolPolicyDecision {
        ToolPolicyDecision {
            allowed: false,
            reason: Some(format!("Tool '{}' requires manual approval", ctx.tool_name)),
            metadata: serde_json::json!({"requires_approval": true}),
        }
    }
}
