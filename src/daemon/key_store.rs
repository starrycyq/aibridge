use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// 统一 keys.json schema 标识，Go/Rust 双端共享同一份配置文件
pub const KEYS_SCHEMA: &str = "aibridged/keys/v1";

/// 单个模型配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

/// 单个 provider 的凭证配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyConfig {
    pub api_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<ModelConfig>,
}

/// keys.json 文件结构（与 Go 端共享）
/// {
///   "$schema": "aibridged/keys/v1",
///   "providers": {
///     "openai": {"api_key": "sk-xxx", "base_url": null}
///   }
/// }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeysFile {
    #[serde(rename = "$schema")]
    pub schema: String,
    pub providers: HashMap<String, KeyConfig>,
}

pub struct KeyStore {
    path: PathBuf,
    keys: HashMap<String, KeyConfig>,
}

impl KeyStore {
    pub fn new(data_dir: &str) -> Self {
        let path = PathBuf::from(data_dir).join("keys.json");
        let keys = if path.exists() {
            let raw = std::fs::read_to_string(&path).unwrap_or_default();
            if let Ok(file) = serde_json::from_str::<KeysFile>(&raw) {
                migrate_keys(file.providers)
            } else if let Ok(legacy) = serde_json::from_str::<HashMap<String, KeyConfig>>(&raw) {
                migrate_keys(legacy)
            } else {
                HashMap::new()
            }
        } else {
            HashMap::new()
        };
        Self { path, keys }
    }

    pub fn set(&mut self, provider: &str, api_key: &str, base_url: Option<&str>) {
        self.keys.insert(
            provider.into(),
            KeyConfig {
                api_key: api_key.into(),
                base_url: base_url.map(|s| s.into()),
                models: Vec::new(),
            },
        );
        self.save();
    }

    pub fn add_model(&mut self, provider: &str, model: ModelConfig) {
        if let Some(cfg) = self.keys.get_mut(provider) {
            cfg.models.push(model);
            self.save();
        }
    }

    pub fn remove_model(&mut self, provider: &str, model_name: &str) {
        if let Some(cfg) = self.keys.get_mut(provider) {
            cfg.models.retain(|m| m.name != model_name);
            self.save();
        }
    }

    pub fn get(&self, provider: &str) -> Option<&KeyConfig> {
        self.keys.get(provider)
    }

    pub fn list(&self) -> HashMap<String, KeyConfig> {
        self.keys.clone()
    }

    pub fn list_masked(&self) -> HashMap<String, String> {
        self.keys
            .iter()
            .map(|(k, v)| {
                let masked = if v.api_key.len() > 8 {
                    format!(
                        "{}...{}",
                        &v.api_key[..6],
                        &v.api_key[v.api_key.len() - 4..]
                    )
                } else {
                    "****".into()
                };
                (k.clone(), masked)
            })
            .collect()
    }

    pub fn remove(&mut self, provider: &str) {
        self.keys.remove(provider);
        self.save();
    }

    fn save(&self) {
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let file = KeysFile {
            schema: KEYS_SCHEMA.into(),
            providers: self.keys.clone(),
        };
        if let Ok(data) = serde_json::to_string_pretty(&file) {
            let _ = std::fs::write(&self.path, data);
        }
    }
}

/// 迁移旧 keys.json：给已知 provider 补 base_url + models 默认值
fn migrate_keys(mut keys: HashMap<String, KeyConfig>) -> HashMap<String, KeyConfig> {
    let defaults: &[(&str, &str)] = &[
        ("agnes", "https://apihub.agnes-ai.com/v1"),
        ("modelscope", "https://api-inference.modelscope.cn/v1"),
        (
            "tongyi",
            "https://dashscope.aliyuncs.com/compatible-mode/v1",
        ),
        ("teleai", "https://api-maas.teleai.com.cn/v1"),
        ("volc", "https://ark.cn-beijing.volces.com/api/v3"),
        ("xfyun", "https://maas-api.cn-huabei-1.xf-yun.com/v2"),
        ("hunyuan", "https://tokenhub.tencentmaas.com/v1"),
        ("zhipu", "https://open.bigmodel.cn/api/paas/v4"),
    ];
    let default_models: &[(&str, &[&str])] = &[
        ("agnes", &["agnes-2.5-flash", "agnes-image-2.1-flash"]),
        ("modelscope", &["XingChen-AGI/Xing4.0-29B-A4B"]),
        ("tongyi", &["glm-5.4", "qwen-image-2.1-pro"]),
        ("teleai", &["xing4.1-preview"]),
        ("volc", &["deepseek-v4-1-flash-261214"]),
        ("xfyun", &["spark-x2.6-4b"]),
        ("hunyuan", &["hy4-flash"]),
        ("zhipu", &["glm-4.7-flash"]),
    ];
    for (id, url) in defaults {
        let cfg = keys.get_mut(*id);
        if let Some(cfg) = cfg {
            if cfg.base_url.is_none() {
                cfg.base_url = Some(url.to_string());
            }
            if cfg.models.is_empty() {
                if let Some(&[ref models]) = default_models.iter().find(|(k, _)| k == id) {
                    cfg.models = models
                        .iter()
                        .map(|&m| ModelConfig {
                            name: m.to_string(),
                            url: None,
                            kind: Some("chat".to_string()),
                        })
                        .collect();
                }
            }
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_store_new() {
        let dir = std::env::temp_dir().join("aibridge_test_keys");
        let _ = std::fs::create_dir_all(&dir);
        let ks = KeyStore::new(&dir.to_string_lossy());
        assert!(ks.list().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_key_store_set_and_get() {
        let dir = std::env::temp_dir().join("aibridge_test_keys_set");
        let _ = std::fs::create_dir_all(&dir);
        let mut ks = KeyStore::new(&dir.to_string_lossy());
        ks.set("openai", "sk-test123", None);
        let config = ks.get("openai");
        assert!(config.is_some());
        assert_eq!(config.unwrap().api_key, "sk-test123");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_key_store_list_masked() {
        let dir = std::env::temp_dir().join("aibridge_test_keys_masked");
        let _ = std::fs::create_dir_all(&dir);
        let mut ks = KeyStore::new(&dir.to_string_lossy());
        ks.set("openai", "sk-abcdefghijklmnop", None);
        let masked = ks.list_masked();
        assert_eq!(masked.len(), 1);
        let val = masked.get("openai").unwrap();
        assert!(val.starts_with("sk-abc"));
        assert!(val.ends_with("mnop"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_key_store_remove() {
        let dir = std::env::temp_dir().join("aibridge_test_keys_remove");
        let _ = std::fs::create_dir_all(&dir);
        let mut ks = KeyStore::new(&dir.to_string_lossy());
        ks.set("openai", "sk-test", None);
        assert!(ks.get("openai").is_some());
        ks.remove("openai");
        assert!(ks.get("openai").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_key_store_persistence() {
        let dir = std::env::temp_dir().join("aibridge_test_keys_persist");
        let _ = std::fs::create_dir_all(&dir);
        {
            let mut ks = KeyStore::new(&dir.to_string_lossy());
            ks.set("openai", "sk-persist", None);
        }
        {
            let ks = KeyStore::new(&dir.to_string_lossy());
            let config = ks.get("openai");
            assert!(config.is_some());
            assert_eq!(config.unwrap().api_key, "sk-persist");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_key_store_writes_schema_version() {
        let dir = std::env::temp_dir().join("aibridge_test_keys_schema");
        let _ = std::fs::create_dir_all(&dir);
        {
            let mut ks = KeyStore::new(&dir.to_string_lossy());
            ks.set("deepseek", "sk-test", None);
        }
        let raw = std::fs::read_to_string(dir.join("keys.json")).unwrap();
        assert!(raw.contains("$schema"));
        assert!(raw.contains(KEYS_SCHEMA));
        assert!(raw.contains("providers"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_key_store_reads_legacy_format() {
        // 旧格式：直接是 HashMap<String, KeyConfig>，无 $schema 包裹
        let dir = std::env::temp_dir().join("aibridge_test_keys_legacy");
        let _ = std::fs::create_dir_all(&dir);
        let legacy = r#"{"openai":{"api_key":"sk-legacy","base_url":null}}"#;
        std::fs::write(dir.join("keys.json"), legacy).unwrap();
        let ks = KeyStore::new(&dir.to_string_lossy());
        assert_eq!(ks.get("openai").unwrap().api_key, "sk-legacy");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_key_store_base_url_roundtrip() {
        let dir = std::env::temp_dir().join("aibridge_test_keys_baseurl");
        let _ = std::fs::create_dir_all(&dir);
        {
            let mut ks = KeyStore::new(&dir.to_string_lossy());
            ks.set("openai", "sk-test", Some("https://custom.openai.com/v1"));
        }
        {
            let ks = KeyStore::new(&dir.to_string_lossy());
            let cfg = ks.get("openai").unwrap();
            assert_eq!(cfg.api_key, "sk-test");
            assert_eq!(
                cfg.base_url.as_deref(),
                Some("https://custom.openai.com/v1")
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
