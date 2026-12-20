use serde_json::Value;

use crate::error::Result;
use crate::tools::Tools;

fn run_git(args: &[&str]) -> Result<String> {
    let output = std::process::Command::new("git")
        .args(args)
        .output()
        .map_err(|e| crate::error::AiError::Tool(format!("Git command failed: {e}")))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(crate::error::AiError::Tool(format!("Git error: {stderr}")))
    }
}

pub fn register(tools: &mut Tools) {
    tools.register_sync(
        "git_status",
        "Show git status of the repository",
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Repository path"}
            },
            "required": ["path"]
        }),
        |args| {
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| crate::error::AiError::Tool("Missing 'path' argument".into()))?;
            std::env::set_current_dir(path)
                .map_err(|e| crate::error::AiError::Tool(format!("Failed to change dir: {e}")))?;
            let status = run_git(&["status", "--porcelain"])?;
            Ok(Value::String(status))
        },
    );

    tools.register_sync(
        "git_log",
        "Show git commit log",
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Repository path"},
                "max_count": {"type": "integer", "description": "Number of commits to show"}
            },
            "required": ["path"]
        }),
        |args| {
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| crate::error::AiError::Tool("Missing 'path' argument".into()))?;
            let max = args
                .get("max_count")
                .and_then(|v| v.as_i64())
                .unwrap_or(10)
                .to_string();
            std::env::set_current_dir(path)
                .map_err(|e| crate::error::AiError::Tool(format!("Failed to change dir: {e}")))?;
            let log = run_git(&["log", &format!("--max-count={}", max), "--oneline"])?;
            Ok(Value::String(log))
        },
    );

    tools.register_sync(
        "git_diff",
        "Show git diff (unstaged changes)",
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Repository path"}
            },
            "required": ["path"]
        }),
        |args| {
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| crate::error::AiError::Tool("Missing 'path' argument".into()))?;
            std::env::set_current_dir(path)
                .map_err(|e| crate::error::AiError::Tool(format!("Failed to change dir: {e}")))?;
            let diff = run_git(&["diff"])?;
            Ok(Value::String(diff))
        },
    );
}
