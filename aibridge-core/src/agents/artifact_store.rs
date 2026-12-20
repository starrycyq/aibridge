use std::collections::HashMap;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::error::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artifact {
    pub id: String,
    pub name: String,
    pub content_type: String,
    pub data: Vec<u8>,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactRef {
    pub artifact_id: String,
    pub name: String,
}

#[async_trait]
pub trait ArtifactStore: Send + Sync {
    async fn save(&self, artifact: Artifact) -> Result<()>;
    async fn get(&self, id: &str) -> Result<Option<Artifact>>;
    async fn delete(&self, id: &str) -> Result<()>;
    async fn list(&self) -> Result<Vec<ArtifactRef>>;
}

pub struct InMemoryArtifactStore {
    artifacts: tokio::sync::RwLock<HashMap<String, Artifact>>,
}

impl InMemoryArtifactStore {
    pub fn new() -> Self {
        Self {
            artifacts: tokio::sync::RwLock::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl ArtifactStore for InMemoryArtifactStore {
    async fn save(&self, artifact: Artifact) -> Result<()> {
        let mut store = self.artifacts.write().await;
        store.insert(artifact.id.clone(), artifact);
        Ok(())
    }

    async fn get(&self, id: &str) -> Result<Option<Artifact>> {
        let store = self.artifacts.read().await;
        Ok(store.get(id).cloned())
    }

    async fn delete(&self, id: &str) -> Result<()> {
        let mut store = self.artifacts.write().await;
        store.remove(id);
        Ok(())
    }

    async fn list(&self) -> Result<Vec<ArtifactRef>> {
        let store = self.artifacts.read().await;
        Ok(store
            .values()
            .map(|a| ArtifactRef {
                artifact_id: a.id.clone(),
                name: a.name.clone(),
            })
            .collect())
    }
}

pub struct FileArtifactStore {
    base_path: std::path::PathBuf,
}

impl FileArtifactStore {
    pub fn new(base_path: &str) -> Self {
        Self {
            base_path: std::path::PathBuf::from(base_path),
        }
    }
}

#[async_trait]
impl ArtifactStore for FileArtifactStore {
    async fn save(&self, artifact: Artifact) -> Result<()> {
        tokio::fs::create_dir_all(&self.base_path)
            .await
            .map_err(|e| crate::error::AiError::Artifact(e.to_string()))?;
        let path = self.base_path.join(format!("{}.json", artifact.id));
        let data = serde_json::to_vec(&artifact)?;
        tokio::fs::write(&path, data)
            .await
            .map_err(|e| crate::error::AiError::Artifact(e.to_string()))
    }

    async fn get(&self, id: &str) -> Result<Option<Artifact>> {
        let path = self.base_path.join(format!("{}.json", id));
        if !path.exists() {
            return Ok(None);
        }
        let data = tokio::fs::read(&path)
            .await
            .map_err(|e| crate::error::AiError::Artifact(e.to_string()))?;
        let artifact: Artifact = serde_json::from_slice(&data)?;
        Ok(Some(artifact))
    }

    async fn delete(&self, id: &str) -> Result<()> {
        let path = self.base_path.join(format!("{}.json", id));
        if path.exists() {
            tokio::fs::remove_file(&path)
                .await
                .map_err(|e| crate::error::AiError::Artifact(e.to_string()))?;
        }
        Ok(())
    }

    async fn list(&self) -> Result<Vec<ArtifactRef>> {
        let mut refs = Vec::new();
        let mut read_dir = tokio::fs::read_dir(&self.base_path)
            .await
            .map_err(|e| crate::error::AiError::Artifact(e.to_string()))?;
        while let Some(entry) = read_dir
            .next_entry()
            .await
            .map_err(|e| crate::error::AiError::Artifact(e.to_string()))?
        {
            let data = tokio::fs::read(entry.path())
                .await
                .map_err(|e| crate::error::AiError::Artifact(e.to_string()))?;
            if let Ok(artifact) = serde_json::from_slice::<Artifact>(&data) {
                refs.push(ArtifactRef {
                    artifact_id: artifact.id,
                    name: artifact.name,
                });
            }
        }
        Ok(refs)
    }
}
