use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::message::ChatMessage;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub name: String,
    pub model: String,
    pub instructions: String,
    pub tools: Vec<String>,
    pub tool_choice: Option<String>,
}

impl Agent {
    pub fn new(name: &str, model: &str, instructions: &str) -> Self {
        Self {
            name: name.into(),
            model: model.into(),
            instructions: instructions.into(),
            tools: vec![],
            tool_choice: None,
        }
    }

    pub fn with_tools(mut self, tools: Vec<String>) -> Self {
        self.tools = tools;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunState {
    pub thread_id: String,
    pub agent_name: String,
    pub messages: Vec<ChatMessage>,
    pub metadata: HashMap<String, String>,
    pub status: RunStatus,
    pub run_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RunStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Interrupted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunResult {
    pub final_output: Option<String>,
    pub messages: Vec<ChatMessage>,
    pub intermediate_responses: Vec<crate::message::ChatCompletionResponse>,
    pub tool_events: Vec<serde_json::Value>,
    pub tool_policy_events: Vec<serde_json::Value>,
    pub run_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunStep {
    pub step_type: StepType,
    pub output: Option<String>,
    pub tool_calls: Option<Vec<crate::message::ToolCall>>,
    pub tool_results: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StepType {
    Think,
    ToolCall,
    ToolResult,
    Final,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredRunState {
    pub thread_id: String,
    pub agent_name: String,
    pub state: Vec<u8>,
}
