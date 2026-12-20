//! 用量统计：按 provider 累计请求数和 token 用量，定期持久化到 ~/.aibridged/usage.json

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderUsage {
    pub requests: u64,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
    pub errors: u64,
    pub last_used: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageStats {
    #[serde(rename = "$schema")]
    pub schema: String,
    pub providers: HashMap<String, ProviderUsage>,
    pub started_at: i64,
}

impl UsageStats {
    pub const SCHEMA: &'static str = "aibridged/usage/v1";

    pub fn new() -> Self {
        Self {
            schema: Self::SCHEMA.into(),
            providers: HashMap::new(),
            started_at: chrono::Utc::now().timestamp(),
        }
    }
}

pub struct UsageTracker {
    stats: Arc<Mutex<UsageStats>>,
    path: PathBuf,
}

impl UsageTracker {
    pub fn new(data_dir: &PathBuf) -> Self {
        let path = data_dir.join("usage.json");
        let stats = if path.exists() {
            std::fs::read_to_string(&path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(UsageStats::new)
        } else {
            UsageStats::new()
        };
        Self {
            stats: Arc::new(Mutex::new(stats)),
            path,
        }
    }

    /// 记录一次成功调用
    pub async fn record_success(
        &self,
        provider: &str,
        prompt_tokens: Option<i32>,
        completion_tokens: Option<i32>,
    ) {
        let mut stats = self.stats.lock().await;
        let entry = stats.providers.entry(provider.into()).or_default();
        entry.requests += 1;
        if let Some(pt) = prompt_tokens {
            entry.prompt_tokens += pt as u64;
        }
        if let Some(ct) = completion_tokens {
            entry.completion_tokens += ct as u64;
        }
        entry.total_tokens = entry.prompt_tokens + entry.completion_tokens;
        entry.last_used = Some(chrono::Utc::now().timestamp());
        drop(stats);
        self.save_async().await;
    }

    /// 记录一次失败调用
    pub async fn record_error(&self, provider: &str) {
        let mut stats = self.stats.lock().await;
        let entry = stats.providers.entry(provider.into()).or_default();
        entry.errors += 1;
        entry.last_used = Some(chrono::Utc::now().timestamp());
        drop(stats);
        self.save_async().await;
    }

    /// 获取当前统计快照
    pub async fn snapshot(&self) -> UsageStats {
        self.stats.lock().await.clone()
    }

    /// 重置统计
    pub async fn reset(&self) {
        let mut stats = self.stats.lock().await;
        *stats = UsageStats::new();
        drop(stats);
        self.save_async().await;
    }

    async fn save_async(&self) {
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let stats = self.stats.lock().await.clone();
        if let Ok(data) = serde_json::to_string_pretty(&stats) {
            let _ = tokio::fs::write(&self.path, data).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_record_success() {
        let dir = std::env::temp_dir().join("aibridge_test_usage_success");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let tracker = UsageTracker::new(&dir);
        tracker.record_success("openai", Some(100), Some(50)).await;
        tracker.record_success("openai", Some(200), Some(80)).await;

        let stats = tracker.snapshot().await;
        let openai = stats.providers.get("openai").unwrap();
        assert_eq!(openai.requests, 2);
        assert_eq!(openai.prompt_tokens, 300);
        assert_eq!(openai.completion_tokens, 130);
        assert_eq!(openai.total_tokens, 430);
        assert_eq!(openai.errors, 0);
        assert!(openai.last_used.is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_record_error() {
        let dir = std::env::temp_dir().join("aibridge_test_usage_error");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let tracker = UsageTracker::new(&dir);
        tracker.record_error("deepseek").await;
        tracker.record_error("deepseek").await;

        let stats = tracker.snapshot().await;
        let deepseek = stats.providers.get("deepseek").unwrap();
        assert_eq!(deepseek.errors, 2);
        assert_eq!(deepseek.requests, 0);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_persistence() {
        let dir = std::env::temp_dir().join("aibridge_test_usage_persist");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        {
            let tracker = UsageTracker::new(&dir);
            tracker.record_success("openai", Some(10), Some(5)).await;
        }
        {
            let tracker = UsageTracker::new(&dir);
            let stats = tracker.snapshot().await;
            let openai = stats.providers.get("openai").unwrap();
            assert_eq!(openai.requests, 1);
            assert_eq!(openai.total_tokens, 15);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_reset() {
        let dir = std::env::temp_dir().join("aibridge_test_usage_reset");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let tracker = UsageTracker::new(&dir);
        tracker.record_success("openai", Some(10), Some(5)).await;
        assert!(!tracker.snapshot().await.providers.is_empty());

        tracker.reset().await;
        assert!(tracker.snapshot().await.providers.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_schema_version_written() {
        let dir = std::env::temp_dir().join("aibridge_test_usage_schema");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        {
            let tracker = UsageTracker::new(&dir);
            tracker.record_success("openai", Some(10), Some(5)).await;
        }
        let raw = std::fs::read_to_string(dir.join("usage.json")).unwrap();
        assert!(raw.contains("$schema"));
        assert!(raw.contains(UsageStats::SCHEMA));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
