use crate::tools::Tools;

pub fn register(tools: &mut Tools) {
    tools.register_sync(
        "run_command",
        "Run a shell command and get its output",
        serde_json::json!({
            "type": "object",
            "properties": {
                "command": {"type": "string", "description": "Command to run"},
                "workdir": {"type": "string", "description": "Working directory"}
            },
            "required": ["command"]
        }),
        |args| {
            let command = args
                .get("command")
                .and_then(|v| v.as_str())
                .ok_or_else(|| crate::error::AiError::Tool("Missing 'command' argument".into()))?;

            let workdir = args.get("workdir").and_then(|v| v.as_str());

            let mut cmd = if cfg!(target_os = "windows") {
                let mut c = std::process::Command::new("cmd");
                c.arg("/C").arg(command);
                c
            } else {
                let mut c = std::process::Command::new("sh");
                c.arg("-c").arg(command);
                c
            };

            if let Some(dir) = workdir {
                cmd.current_dir(dir);
            }

            let output = cmd
                .output()
                .map_err(|e| crate::error::AiError::Tool(format!("Command failed: {e}")))?;

            let stdout = String::from_utf8_lossy(&output.stdout).to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();

            Ok(serde_json::json!({
                "stdout": stdout,
                "stderr": stderr,
                "exit_code": output.status.code().unwrap_or(-1)
            }))
        },
    );
}
