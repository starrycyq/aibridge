use std::process::{Command, Stdio};
use std::time::Instant;

use crate::error::{AiError, Result};

#[derive(Debug, Clone)]
pub struct ExecutionOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub duration_ms: u64,
}

#[derive(Debug, Clone)]
pub struct ExecutorConfig {
    pub timeout_secs: u64,
    pub max_output_size: usize,
    pub working_dir: Option<String>,
    pub env_vars: Vec<(String, String)>,
}

impl Default for ExecutorConfig {
    fn default() -> Self {
        Self {
            timeout_secs: 30,
            max_output_size: 100_000,
            working_dir: None,
            env_vars: Vec::new(),
        }
    }
}

pub struct Executor {
    config: ExecutorConfig,
}

impl Executor {
    pub fn new() -> Self {
        Self {
            config: ExecutorConfig::default(),
        }
    }

    pub fn with_config(config: ExecutorConfig) -> Self {
        Self { config }
    }

    pub fn execute(&self, code: &str, language: &str) -> Result<ExecutionOutput> {
        let start = Instant::now();
        let result = self.execute_internal(code, language)?;
        let duration_ms = start.elapsed().as_millis() as u64;
        Ok(ExecutionOutput {
            duration_ms,
            stdout: if result.stdout.len() > self.config.max_output_size {
                let mut s = result.stdout[..self.config.max_output_size].to_string();
                s.push_str("\n... (truncated)");
                s
            } else {
                result.stdout
            },
            ..result
        })
    }

    fn execute_internal(&self, code: &str, language: &str) -> Result<ExecutionOutput> {
        let lang = language.to_lowercase();
        match lang.as_str() {
            "python" | "py" => self.exec(code, &self.find_python()?, &["-c"]),
            "javascript" | "js" => self.exec(code, &self.find_node()?, &["-e"]),
            "typescript" | "ts" => self.exec(code, &self.find_tsx()?, &["--eval"]),
            "bash" | "shell" | "sh" => {
                if cfg!(target_os = "windows") {
                    self.exec(code, "cmd.exe", &["/c"])
                } else {
                    self.exec(code, "/bin/bash", &["-c"])
                }
            }
            "sql" => Err(AiError::Tool(
                "SQL execution requires database connection, not supported yet".into(),
            )),
            _ => Err(AiError::Tool(format!("Unsupported language: {}", language))),
        }
    }

    fn exec(&self, code: &str, program: &str, args: &[&str]) -> Result<ExecutionOutput> {
        let mut cmd = Command::new(program);
        cmd.args(args)
            .arg(code)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        if let Some(dir) = &self.config.working_dir {
            cmd.current_dir(dir);
        }
        for (k, v) in &self.config.env_vars {
            cmd.env(k, v);
        }

        let child = cmd
            .spawn()
            .map_err(|e| AiError::Tool(format!("Failed to spawn process: {}", e)))?;

        let output = child
            .wait_with_output()
            .map_err(|e| AiError::Tool(format!("Failed to wait for process: {}", e)))?;

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let exit_code = output.status.code().unwrap_or(-1);

        Ok(ExecutionOutput {
            success: output.status.success(),
            stdout,
            stderr,
            exit_code,
            duration_ms: 0,
        })
    }

    fn find_python(&self) -> Result<String> {
        let candidates = if cfg!(target_os = "windows") {
            &["python", "python3", "py"][..]
        } else {
            &["python3", "python"][..]
        };
        for c in candidates {
            if Command::new(c).arg("--version").output().is_ok() {
                return Ok(c.to_string());
            }
        }
        Err(AiError::Tool("Python interpreter not found".into()))
    }

    fn find_node(&self) -> Result<String> {
        for c in &["node", "nodejs"] {
            if Command::new(c).arg("--version").output().is_ok() {
                return Ok(c.to_string());
            }
        }
        Err(AiError::Tool("Node.js not found".into()))
    }

    fn find_tsx(&self) -> Result<String> {
        if Command::new("tsx").arg("--version").output().is_ok() {
            return Ok("tsx".into());
        }
        if Command::new("npx")
            .arg("tsx")
            .arg("--version")
            .output()
            .is_ok()
        {
            return Ok("npx tsx".into());
        }
        Err(AiError::Tool(
            "tsx not found. Install: npm install -g tsx".into(),
        ))
    }
}

impl Default for Executor {
    fn default() -> Self {
        Self::new()
    }
}

pub struct NoopExecutor;

impl NoopExecutor {
    pub fn new() -> Self {
        Self
    }

    pub fn execute(&self, code: &str, _language: &str) -> Result<ExecutionOutput> {
        Ok(ExecutionOutput {
            success: true,
            stdout: format!("[dry-run] would execute: {}\n", code),
            stderr: String::new(),
            exit_code: 0,
            duration_ms: 0,
        })
    }
}

impl Default for NoopExecutor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_executor_new() {
        let ex = Executor::new();
        assert_eq!(ex.config.timeout_secs, 30);
    }

    #[test]
    fn test_executor_config_default() {
        let cfg = ExecutorConfig::default();
        assert_eq!(cfg.timeout_secs, 30);
    }

    #[test]
    fn test_executor_python_hello() {
        let ex = Executor::new();
        let result = ex.execute("print('hello from python')", "python");
        if let Ok(out) = result {
            assert!(out.success);
            assert!(out.stdout.contains("hello from python"));
        }
    }

    #[test]
    fn test_executor_invalid_language() {
        let ex = Executor::new();
        let result = ex.execute("code", "brainfuck");
        assert!(result.is_err());
    }

    #[test]
    fn test_executor_bash_echo() {
        let ex = Executor::new();
        let result = ex.execute("echo hello", "bash");
        if let Ok(out) = result {
            assert!(out.success);
        }
    }

    #[test]
    fn test_noop_executor_new() {
        let noop = NoopExecutor::new();
        let result = noop.execute("print('hi')", "python").unwrap();
        assert!(result.success);
        assert!(result.stdout.contains("dry-run"));
    }

    #[test]
    fn test_noop_executor_all_languages() {
        let noop = NoopExecutor::new();
        for lang in &["python", "js", "bash", "sql"] {
            let result = noop.execute("code", lang).unwrap();
            assert!(result.success, "NoopExecutor should succeed for {}", lang);
        }
    }
}
