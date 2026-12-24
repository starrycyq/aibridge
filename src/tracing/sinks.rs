use std::sync::Arc;

use async_trait::async_trait;
use tokio::sync::RwLock;

use crate::error::Result;
use crate::tracing::events::TraceEvent;

#[async_trait]
pub trait TraceSink: Send + Sync {
    async fn emit(&self, event: TraceEvent) -> Result<()>;
    async fn flush(&self) -> Result<()>;
}

pub struct InMemoryTraceSink {
    events: Arc<RwLock<Vec<TraceEvent>>>,
}

impl InMemoryTraceSink {
    pub fn new() -> Self {
        Self {
            events: Arc::new(RwLock::new(Vec::new())),
        }
    }

    pub async fn events(&self) -> Vec<TraceEvent> {
        self.events.read().await.clone()
    }
}

#[async_trait]
impl TraceSink for InMemoryTraceSink {
    async fn emit(&self, event: TraceEvent) -> Result<()> {
        self.events.write().await.push(event);
        Ok(())
    }

    async fn flush(&self) -> Result<()> {
        Ok(())
    }
}

pub struct ConsoleTraceSink;

#[async_trait]
impl TraceSink for ConsoleTraceSink {
    async fn emit(&self, event: TraceEvent) -> Result<()> {
        println!(
            "[TRACE] {} | {} | {}",
            event.event_type,
            event.agent_name,
            serde_json::to_string(&event.data).unwrap_or_default()
        );
        Ok(())
    }

    async fn flush(&self) -> Result<()> {
        Ok(())
    }
}

pub struct FileTraceSink {
    path: std::path::PathBuf,
}

impl FileTraceSink {
    pub fn new(path: &str) -> Self {
        Self {
            path: std::path::PathBuf::from(path),
        }
    }
}

#[async_trait]
impl TraceSink for FileTraceSink {
    async fn emit(&self, event: TraceEvent) -> Result<()> {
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

    async fn flush(&self) -> Result<()> {
        Ok(())
    }
}

pub struct TraceStoreSink {
    store: Arc<dyn crate::tracing::store::TraceStore>,
}

impl TraceStoreSink {
    pub fn new(store: Arc<dyn crate::tracing::store::TraceStore>) -> Self {
        Self { store }
    }
}

#[async_trait]
impl TraceSink for TraceStoreSink {
    async fn emit(&self, event: TraceEvent) -> Result<()> {
        self.store.save(event).await
    }

    async fn flush(&self) -> Result<()> {
        Ok(())
    }
}

pub fn emit_event(sinks: &[Arc<dyn TraceSink>], event: TraceEvent) {
    for sink in sinks {
        tokio::spawn({
            let sink = Arc::clone(sink);
            let event = event.clone();
            async move {
                let _ = sink.emit(event).await;
            }
        });
    }
}
