use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceEvent {
    pub event_type: String,
    pub trace_id: String,
    pub agent_name: String,
    pub run_name: Option<String>,
    pub parent_run_id: Option<String>,
    pub group_id: Option<String>,
    pub tags: Vec<String>,
    pub metadata: serde_json::Value,
    pub data: serde_json::Value,
    pub timestamp: i64,
}

impl TraceEvent {
    pub fn new(
        event_type: &str,
        trace_id: &str,
        agent_name: &str,
        data: serde_json::Value,
    ) -> Self {
        Self {
            event_type: event_type.into(),
            trace_id: trace_id.into(),
            agent_name: agent_name.into(),
            run_name: None,
            parent_run_id: None,
            group_id: None,
            tags: vec![],
            metadata: serde_json::Value::Null,
            data,
            timestamp: chrono::Utc::now().timestamp_millis(),
        }
    }
}
