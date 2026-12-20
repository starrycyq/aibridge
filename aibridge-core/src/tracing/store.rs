use async_trait::async_trait;
use tokio::sync::RwLock;

use crate::error::Result;
use crate::tracing::events::TraceEvent;

#[async_trait]
pub trait TraceStore: Send + Sync {
    async fn save(&self, event: TraceEvent) -> Result<()>;
    async fn query(&self, trace_id: &str) -> Result<Vec<TraceEvent>>;
    async fn list_traces(&self) -> Result<Vec<String>>;
}

pub struct InMemoryTraceStore {
    events: RwLock<Vec<TraceEvent>>,
}

impl InMemoryTraceStore {
    pub fn new() -> Self {
        Self {
            events: RwLock::new(Vec::new()),
        }
    }
}

#[async_trait]
impl TraceStore for InMemoryTraceStore {
    async fn save(&self, event: TraceEvent) -> Result<()> {
        self.events.write().await.push(event);
        Ok(())
    }

    async fn query(&self, trace_id: &str) -> Result<Vec<TraceEvent>> {
        let events = self.events.read().await;
        Ok(events
            .iter()
            .filter(|e| e.trace_id == trace_id)
            .cloned()
            .collect())
    }

    async fn list_traces(&self) -> Result<Vec<String>> {
        let events = self.events.read().await;
        let mut ids: Vec<String> = events.iter().map(|e| e.trace_id.clone()).collect();
        ids.sort();
        ids.dedup();
        Ok(ids)
    }
}

pub struct JsonlTraceStore {
    path: std::path::PathBuf,
}

impl JsonlTraceStore {
    pub fn new(path: &str) -> Self {
        Self {
            path: std::path::PathBuf::from(path),
        }
    }
}

#[async_trait]
impl TraceStore for JsonlTraceStore {
    async fn save(&self, event: TraceEvent) -> Result<()> {
        let line = serde_json::to_string(&event)?;
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .await
            .map_err(|e| crate::error::AiError::Tracing(e.to_string()))?;
        tokio::io::AsyncWriteExt::write_all(&mut file, format!("{}\n", line).as_bytes())
            .await
            .map_err(|e| crate::error::AiError::Tracing(e.to_string()))
    }

    async fn query(&self, trace_id: &str) -> Result<Vec<TraceEvent>> {
        let content = tokio::fs::read_to_string(&self.path)
            .await
            .map_err(|e| crate::error::AiError::Tracing(e.to_string()))?;
        let mut events = Vec::new();
        for line in content.lines() {
            if let Ok(event) = serde_json::from_str::<TraceEvent>(line) {
                if event.trace_id == trace_id {
                    events.push(event);
                }
            }
        }
        Ok(events)
    }

    async fn list_traces(&self) -> Result<Vec<String>> {
        let content = tokio::fs::read_to_string(&self.path)
            .await
            .map_err(|e| crate::error::AiError::Tracing(e.to_string()))?;
        let mut ids: Vec<String> = content
            .lines()
            .filter_map(|line| serde_json::from_str::<TraceEvent>(line).ok())
            .map(|e| e.trace_id)
            .collect();
        ids.sort();
        ids.dedup();
        Ok(ids)
    }
}
