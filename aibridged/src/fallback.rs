//! Provider fallback 配置：主 provider 失败时自动切换到备用 provider
//!
//! 配置文件 ~/.aibridged/fallback.json：
//! {
//!   "$schema": "aibridged/fallback/v1",
//!   "chains": {
//!     "openai": ["deepseek", "qwen"],
//!     "deepseek": ["qwen"]
//!   }
//! }

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const FALLBACK_SCHEMA: &str = "aibridged/fallback/v1";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FallbackConfig {
    #[serde(rename = "$schema")]
    pub schema: String,
    /// 主 provider → 备用 provider 列表（按优先级排序）
    pub chains: HashMap<String, Vec<String>>,
}

impl FallbackConfig {
    pub fn new() -> Self {
        Self {
            schema: FALLBACK_SCHEMA.into(),
            chains: HashMap::new(),
        }
    }
}

pub struct FallbackManager {
    config: FallbackConfig,
    path: PathBuf,
}

impl FallbackManager {
    pub fn new(data_dir: &PathBuf) -> Self {
        let path = data_dir.join("fallback.json");
        let config = if path.exists() {
            std::fs::read_to_string(&path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(FallbackConfig::new)
        } else {
            FallbackConfig::new()
        };
        Self { config, path }
    }

    /// 获取某个 provider 的 fallback 链
    pub fn get_chain(&self, provider: &str) -> &[String] {
        self.config
            .chains
            .get(provider)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// 设置 fallback 链
    pub fn set_chain(&mut self, provider: &str, chain: Vec<String>) {
        self.config.chains.insert(provider.into(), chain);
        self.save();
    }

    /// 删除 fallback 链
    pub fn remove_chain(&mut self, provider: &str) {
        self.config.chains.remove(provider);
        self.save();
    }

    /// 获取完整配置（用于 API 展示）
    pub fn config(&self) -> &FallbackConfig {
        &self.config
    }

    fn save(&self) {
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(data) = serde_json::to_string_pretty(&self.config) {
            let _ = std::fs::write(&self.path, data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_and_get_chain() {
        let dir = std::env::temp_dir().join("aibridge_test_fallback_set");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut mgr = FallbackManager::new(&dir);
        mgr.set_chain("openai", vec!["deepseek".into(), "qwen".into()]);

        let chain = mgr.get_chain("openai");
        assert_eq!(chain.len(), 2);
        assert_eq!(chain[0], "deepseek");
        assert_eq!(chain[1], "qwen");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_persistence() {
        let dir = std::env::temp_dir().join("aibridge_test_fallback_persist");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        {
            let mut mgr = FallbackManager::new(&dir);
            mgr.set_chain("openai", vec!["deepseek".into()]);
        }
        {
            let mgr = FallbackManager::new(&dir);
            let chain = mgr.get_chain("openai");
            assert_eq!(chain.len(), 1);
            assert_eq!(chain[0], "deepseek");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_remove_chain() {
        let dir = std::env::temp_dir().join("aibridge_test_fallback_remove");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut mgr = FallbackManager::new(&dir);
        mgr.set_chain("openai", vec!["deepseek".into()]);
        assert!(!mgr.get_chain("openai").is_empty());

        mgr.remove_chain("openai");
        assert!(mgr.get_chain("openai").is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_empty_chain_for_unknown() {
        let dir = std::env::temp_dir().join("aibridge_test_fallback_unknown");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mgr = FallbackManager::new(&dir);
        assert!(mgr.get_chain("nonexistent").is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_schema_written() {
        let dir = std::env::temp_dir().join("aibridge_test_fallback_schema");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        {
            let mut mgr = FallbackManager::new(&dir);
            mgr.set_chain("openai", vec!["deepseek".into()]);
        }
        let raw = std::fs::read_to_string(dir.join("fallback.json")).unwrap();
        assert!(raw.contains("$schema"));
        assert!(raw.contains(FALLBACK_SCHEMA));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
