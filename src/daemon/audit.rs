//! 审计日志：记录每次请求的元数据到 ~/.aibridged/audit.log（追加写）

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub timestamp: i64,
    pub provider: String,
    pub model: String,
    pub session: Option<String>,
    pub success: bool,
    pub error: Option<String>,
    pub prompt_tokens: Option<i32>,
    pub completion_tokens: Option<i32>,
    pub duration_ms: u64,
    pub client: Option<String>,
}

impl AuditEntry {
    pub fn new(provider: String, model: String) -> Self {
        Self {
            timestamp: chrono::Utc::now().timestamp(),
            provider,
            model,
            session: None,
            success: false,
            error: None,
            prompt_tokens: None,
            completion_tokens: None,
            duration_ms: 0,
            client: None,
        }
    }
}

pub struct AuditLog {
    path: PathBuf,
    /// 内存缓冲，定期 flush 到磁盘
    buffer: Arc<Mutex<Vec<AuditEntry>>>,
    flush_threshold: usize,
}

impl AuditLog {
    pub fn new(data_dir: &PathBuf) -> Self {
        let path = data_dir.join("audit.log");
        Self {
            path,
            buffer: Arc::new(Mutex::new(Vec::new())),
            flush_threshold: 10,
        }
    }

    /// 记录一条审计日志（异步写文件）
    pub async fn record(&self, mut entry: AuditEntry) {
        if entry.timestamp == 0 {
            entry.timestamp = chrono::Utc::now().timestamp();
        }
        let should_flush = {
            let mut buf = self.buffer.lock().await;
            buf.push(entry);
            buf.len() >= self.flush_threshold
        };
        if should_flush {
            self.flush().await;
        }
    }

    /// 把缓冲区写入磁盘
    pub async fn flush(&self) {
        let entries: Vec<AuditEntry> = {
            let mut buf = self.buffer.lock().await;
            std::mem::take(&mut *buf)
        };
        if entries.is_empty() {
            return;
        }
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // 追加写 NDJSON（每行一个 JSON 对象，便于流式读取）
        let mut lines = String::new();
        for entry in entries {
            if let Ok(json) = serde_json::to_string(&entry) {
                lines.push_str(&json);
                lines.push('\n');
            }
        }
        let result = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .await;
        if let Ok(mut f) = result {
            use tokio::io::AsyncWriteExt;
            let _ = f.write_all(lines.as_bytes()).await;
        }
    }

    /// 读取最近的 N 条审计记录
    pub async fn recent(&self, n: usize) -> Vec<AuditEntry> {
        // 先 flush 缓冲区
        self.flush().await;
        let mut result = Vec::new();
        if let Ok(data) = tokio::fs::read_to_string(&self.path).await {
            for line in data.lines().rev() {
                if line.trim().is_empty() {
                    continue;
                }
                if let Ok(entry) = serde_json::from_str::<AuditEntry>(line) {
                    result.push(entry);
                    if result.len() >= n {
                        break;
                    }
                }
            }
        }
        // 反转成时间正序
        result.reverse();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_record_and_flush() {
        let dir = std::env::temp_dir().join("aibridge_test_audit_basic");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let log = AuditLog::new(&dir);
        let entry = AuditEntry::new("openai".into(), "gpt-4o".into());
        log.record(entry).await;
        log.flush().await;

        let raw = tokio::fs::read_to_string(dir.join("audit.log"))
            .await
            .unwrap();
        assert!(raw.contains("openai"));
        assert!(raw.contains("gpt-4o"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_recent() {
        let dir = std::env::temp_dir().join("aibridge_test_audit_recent");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let log = AuditLog::new(&dir);
        for i in 0..5 {
            let mut entry = AuditEntry::new("openai".into(), format!("gpt-4o-{}", i));
            entry.success = true;
            log.record(entry).await;
        }
        log.flush().await;

        let recent = log.recent(3).await;
        assert_eq!(recent.len(), 3);
        // 应该是最后 3 条
        assert_eq!(recent[0].model, "gpt-4o-2");
        assert_eq!(recent[2].model, "gpt-4o-4");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_auto_flush_at_threshold() {
        let dir = std::env::temp_dir().join("aibridge_test_audit_threshold");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let log = AuditLog::new(&dir);
        // flush_threshold = 10，写 10 条应该自动 flush
        for _ in 0..10 {
            log.record(AuditEntry::new("test".into(), "m".into())).await;
        }
        // 给异步任务一点时间
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;

        let raw = tokio::fs::read_to_string(dir.join("audit.log")).await;
        assert!(raw.is_ok());
        assert!(raw.unwrap().lines().count() >= 10);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
