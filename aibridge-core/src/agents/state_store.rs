use std::collections::HashMap;

use async_trait::async_trait;

use crate::error::Result;

#[async_trait]
pub trait StateStore: Send + Sync {
    async fn save(&self, thread_id: &str, agent_name: &str, state: Vec<u8>) -> Result<()>;
    async fn load(&self, thread_id: &str) -> Result<Option<(String, Vec<u8>)>>;
    async fn delete(&self, thread_id: &str) -> Result<()>;
    async fn list(&self) -> Result<Vec<String>>;
}

pub struct InMemoryStateStore {
    states: tokio::sync::RwLock<HashMap<String, (String, Vec<u8>)>>,
}

impl InMemoryStateStore {
    pub fn new() -> Self {
        Self {
            states: tokio::sync::RwLock::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl StateStore for InMemoryStateStore {
    async fn save(&self, thread_id: &str, agent_name: &str, state: Vec<u8>) -> Result<()> {
        let mut states = self.states.write().await;
        states.insert(thread_id.into(), (agent_name.into(), state));
        Ok(())
    }

    async fn load(&self, thread_id: &str) -> Result<Option<(String, Vec<u8>)>> {
        let states = self.states.read().await;
        Ok(states.get(thread_id).cloned())
    }

    async fn delete(&self, thread_id: &str) -> Result<()> {
        let mut states = self.states.write().await;
        states.remove(thread_id);
        Ok(())
    }

    async fn list(&self) -> Result<Vec<String>> {
        let states = self.states.read().await;
        Ok(states.keys().cloned().collect())
    }
}

pub struct FileStateStore {
    base_path: std::path::PathBuf,
}

impl FileStateStore {
    pub fn new(base_path: &str) -> Self {
        Self {
            base_path: std::path::PathBuf::from(base_path),
        }
    }
}

#[async_trait]
impl StateStore for FileStateStore {
    async fn save(&self, thread_id: &str, agent_name: &str, state: Vec<u8>) -> Result<()> {
        let dir = self.base_path.join(agent_name);
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| crate::error::AiError::State(e.to_string()))?;
        let path = dir.join(format!("{}.json", thread_id));
        tokio::fs::write(&path, &state)
            .await
            .map_err(|e| crate::error::AiError::State(e.to_string()))
    }

    async fn load(&self, thread_id: &str) -> Result<Option<(String, Vec<u8>)>> {
        let _pattern = format!("{}*.json", thread_id);
        let mut read_dir = tokio::fs::read_dir(&self.base_path)
            .await
            .map_err(|e| crate::error::AiError::State(e.to_string()))?;

        while let Some(entry) = read_dir
            .next_entry()
            .await
            .map_err(|e| crate::error::AiError::State(e.to_string()))?
        {
            let path = entry.path();
            if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                if name == thread_id || name.starts_with(&format!("{}.", thread_id)) {
                    let data = tokio::fs::read(&path)
                        .await
                        .map_err(|e| crate::error::AiError::State(e.to_string()))?;
                    let agent_name = path
                        .parent()
                        .and_then(|p| p.file_name())
                        .and_then(|s| s.to_str())
                        .unwrap_or("unknown")
                        .to_string();
                    return Ok(Some((agent_name, data)));
                }
            }
        }
        Ok(None)
    }

    async fn delete(&self, thread_id: &str) -> Result<()> {
        let mut read_dir = tokio::fs::read_dir(&self.base_path)
            .await
            .map_err(|e| crate::error::AiError::State(e.to_string()))?;
        while let Some(entry) = read_dir
            .next_entry()
            .await
            .map_err(|e| crate::error::AiError::State(e.to_string()))?
        {
            let path = entry.path();
            if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                if name == thread_id || name.starts_with(&format!("{}.", thread_id)) {
                    tokio::fs::remove_file(&path)
                        .await
                        .map_err(|e| crate::error::AiError::State(e.to_string()))?;
                }
            }
        }
        Ok(())
    }

    async fn list(&self) -> Result<Vec<String>> {
        let mut ids = Vec::new();
        let mut read_dir = tokio::fs::read_dir(&self.base_path)
            .await
            .map_err(|e| crate::error::AiError::State(e.to_string()))?;
        while let Some(entry) = read_dir
            .next_entry()
            .await
            .map_err(|e| crate::error::AiError::State(e.to_string()))?
        {
            if let Some(name) = entry.path().file_stem().and_then(|s| s.to_str()) {
                ids.push(name.to_string());
            }
        }
        Ok(ids)
    }
}
