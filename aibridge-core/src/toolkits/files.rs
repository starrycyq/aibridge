use std::path::Path;

use serde_json::Value;

use crate::tools::Tools;

pub fn register(tools: &mut Tools) {
    tools.register_sync(
        "read_file",
        "Read the contents of a file",
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Path to the file"}
            },
            "required": ["path"]
        }),
        |args| {
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| crate::error::AiError::Tool("Missing 'path' argument".into()))?;
            let content = std::fs::read_to_string(path)
                .map_err(|e| crate::error::AiError::Tool(format!("Failed to read file: {e}")))?;
            Ok(Value::String(content))
        },
    );

    tools.register_sync(
        "write_file",
        "Write content to a file",
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Path to the file"},
                "content": {"type": "string", "description": "Content to write"}
            },
            "required": ["path", "content"]
        }),
        |args| {
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| crate::error::AiError::Tool("Missing 'path' argument".into()))?;
            let content = args
                .get("content")
                .and_then(|v| v.as_str())
                .ok_or_else(|| crate::error::AiError::Tool("Missing 'content' argument".into()))?;
            if let Some(parent) = Path::new(path).parent() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    crate::error::AiError::Tool(format!("Failed to create dirs: {e}"))
                })?;
            }
            std::fs::write(path, content)
                .map_err(|e| crate::error::AiError::Tool(format!("Failed to write file: {e}")))?;
            Ok(Value::String(format!("Written {} bytes", content.len())))
        },
    );

    tools.register_sync(
        "list_files",
        "List files in a directory",
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Directory path"}
            },
            "required": ["path"]
        }),
        |args| {
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| crate::error::AiError::Tool("Missing 'path' argument".into()))?;
            let entries: Vec<String> = std::fs::read_dir(path)
                .map_err(|e| crate::error::AiError::Tool(format!("Failed to list dir: {e}")))?
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            Ok(Value::Array(
                entries.into_iter().map(Value::String).collect(),
            ))
        },
    );
}
