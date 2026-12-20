use std::sync::Arc;

use crate::agents::artifact_store::ArtifactStore;
use crate::agents::state_store::StateStore;
use crate::tools::ToolPolicy;

pub struct ActiveRunContext {
    pub client: Option<crate::client::Client>,
    pub agent_name: String,
    pub run_name: Option<String>,
    pub trace_id: Option<String>,
    pub parent_run_id: Option<String>,
    pub group_id: Option<String>,
    pub tags: Vec<String>,
    pub metadata: serde_json::Value,
    pub tool_policy: Option<Box<dyn ToolPolicy>>,
    pub trace_sinks: Option<Vec<Arc<dyn crate::tracing::sinks::TraceSink>>>,
    pub artifact_store: Option<Arc<dyn ArtifactStore>>,
    pub state_store: Option<Arc<dyn StateStore>>,
}

impl Clone for ActiveRunContext {
    fn clone(&self) -> Self {
        Self {
            client: self.client.clone(),
            agent_name: self.agent_name.clone(),
            run_name: self.run_name.clone(),
            trace_id: self.trace_id.clone(),
            parent_run_id: self.parent_run_id.clone(),
            group_id: self.group_id.clone(),
            tags: self.tags.clone(),
            metadata: self.metadata.clone(),
            tool_policy: None,
            trace_sinks: self.trace_sinks.clone(),
            artifact_store: self.artifact_store.clone(),
            state_store: self.state_store.clone(),
        }
    }
}

impl ActiveRunContext {
    pub fn new(agent_name: &str) -> Self {
        Self {
            client: None,
            agent_name: agent_name.into(),
            run_name: None,
            trace_id: None,
            parent_run_id: None,
            group_id: None,
            tags: vec![],
            metadata: serde_json::Value::Null,
            tool_policy: None,
            trace_sinks: None,
            artifact_store: None,
            state_store: None,
        }
    }
}

thread_local! {
    static ACTIVE_RUN_CONTEXT: std::cell::RefCell<Option<ActiveRunContext>> = const { std::cell::RefCell::new(None) };
}

pub fn set_active_run_context(ctx: ActiveRunContext) {
    ACTIVE_RUN_CONTEXT.with(|c| {
        *c.borrow_mut() = Some(ctx);
    });
}

pub fn get_active_run_context() -> Option<ActiveRunContext> {
    ACTIVE_RUN_CONTEXT.with(|c| c.borrow().clone())
}

pub fn reset_active_run_context() {
    ACTIVE_RUN_CONTEXT.with(|c| {
        *c.borrow_mut() = None;
    });
}
