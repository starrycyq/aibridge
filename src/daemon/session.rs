use std::path::PathBuf;

use chrono::Utc;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMessage {
    pub role: String,
    pub content: String,
    pub timestamp: String,
    pub provider: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub messages: Vec<SessionMessage>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub updated: String,
    pub created: String,
}

impl Session {
    pub fn new(id: &str) -> Self {
        let now = Utc::now().to_rfc3339();
        Self {
            id: id.into(),
            messages: Vec::new(),
            provider: None,
            model: None,
            updated: now.clone(),
            created: now,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    pub id: String,
    pub messages: usize,
    pub updated: String,
    pub created: String,
}

pub struct SessionManager {
    dir: PathBuf,
}

impl SessionManager {
    pub fn new(data_dir: &str) -> Self {
        let dir = PathBuf::from(data_dir).join("sessions");
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }

    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{}.json", id))
    }

    pub fn list(&self) -> Vec<SessionSummary> {
        let mut list = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                if entry.path().extension().map_or(true, |e| e != "json") {
                    continue;
                }
                if let Some(id) = entry.path().file_stem().and_then(|s| s.to_str()) {
                    let s = self.load(id);
                    list.push(SessionSummary {
                        id: id.into(),
                        messages: s.messages.len(),
                        updated: s.updated.clone(),
                        created: s.created.clone(),
                    });
                }
            }
        }
        list.sort_by(|a, b| b.updated.cmp(&a.updated));
        list
    }

    pub fn load(&self, id: &str) -> Session {
        let path = self.path(id);
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| Session::new(id))
    }

    pub fn push(
        &mut self,
        id: &str,
        role: &str,
        content: &str,
        provider: Option<&str>,
        model: Option<&str>,
    ) -> Session {
        let mut session = self.load(id);
        let msg = SessionMessage {
            role: role.into(),
            content: content.into(),
            timestamp: Utc::now().to_rfc3339(),
            provider: provider.map(|s| s.into()),
            model: model.map(|s| s.into()),
        };
        if let Some(p) = provider {
            session.provider = Some(p.into());
        }
        if let Some(m) = model {
            session.model = Some(m.into());
        }
        session.messages.push(msg);
        session.messages = trim_messages(&session.messages);
        session.updated = Utc::now().to_rfc3339();
        self.save(&session);
        session
    }

    pub fn remove(&self, id: &str) {
        let path = self.path(id);
        let _ = std::fs::remove_file(&path);
    }

    fn save(&self, session: &Session) {
        if let Ok(data) = serde_json::to_string_pretty(session) {
            let _ = std::fs::write(self.path(&session.id), data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_new() {
        let s = Session::new("test-session");
        assert_eq!(s.id, "test-session");
        assert!(s.messages.is_empty());
        assert_eq!(s.created, s.updated);
    }

    #[test]
    fn test_session_push_and_load() {
        let dir = std::env::temp_dir().join("aibridge_test_sessions");
        let _ = std::fs::create_dir_all(&dir.join("sessions"));
        let mut sm = SessionManager::new(&dir.to_string_lossy());

        sm.push("session-1", "user", "hello", Some("openai"), Some("gpt-4o"));
        sm.push(
            "session-1",
            "assistant",
            "hi there",
            Some("openai"),
            Some("gpt-4o"),
        );

        let session = sm.load("session-1");
        assert_eq!(session.messages.len(), 2);
        assert_eq!(session.messages[0].role, "user");
        assert_eq!(session.messages[0].content, "hello");
        assert_eq!(session.messages[1].role, "assistant");
        assert_eq!(session.messages[1].content, "hi there");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_session_list() {
        let dir = std::env::temp_dir().join("aibridge_test_sessions_list");
        let _ = std::fs::create_dir_all(&dir.join("sessions"));
        let mut sm = SessionManager::new(&dir.to_string_lossy());

        sm.push("sess-a", "user", "msg a", None, None);
        sm.push("sess-b", "user", "msg b", None, None);

        let list = sm.list();
        assert_eq!(list.len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_session_remove() {
        let dir = std::env::temp_dir().join("aibridge_test_sessions_remove");
        let _ = std::fs::create_dir_all(&dir.join("sessions"));
        let mut sm = SessionManager::new(&dir.to_string_lossy());

        sm.push("to-remove", "user", "test", None, None);
        assert_eq!(sm.list().len(), 1);

        sm.remove("to-remove");
        assert_eq!(sm.list().len(), 0);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_session_load_nonexistent() {
        let dir = std::env::temp_dir().join("aibridge_test_sessions_nonexist");
        let _ = std::fs::create_dir_all(&dir.join("sessions"));
        let sm = SessionManager::new(&dir.to_string_lossy());

        let session = sm.load("nonexistent");
        assert_eq!(session.id, "nonexistent");
        assert!(session.messages.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_trim_messages_empty() {
        let result = trim_messages(&[]);
        assert!(result.is_empty());
    }

    #[test]
    fn test_trim_messages_under_limit() {
        let msgs = vec![SessionMessage {
            role: "user".into(),
            content: "hello".into(),
            timestamp: "now".into(),
            provider: None,
            model: None,
        }];
        let result = trim_messages(&msgs);
        assert_eq!(result.len(), 1);
    }
}

fn trim_messages(msgs: &[SessionMessage]) -> Vec<SessionMessage> {
    const MAX_TOKENS: usize = 32000;
    let mut total = 0usize;
    let mut result = Vec::new();
    for msg in msgs.iter().rev() {
        let tokens = (msg.content.len() / 2).max(1);
        if total + tokens > MAX_TOKENS && !result.is_empty() {
            break;
        }
        total += tokens;
        result.push(msg.clone());
    }
    result.reverse();
    result
}
