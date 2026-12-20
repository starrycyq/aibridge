use regex::Regex;

#[derive(Debug, Clone)]
pub struct ValidationOutput {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

const DANGEROUS_PATTERNS: &[(&str, &str)] = &[
    (r"\beval\s*\(", "Prohibited: eval()"),
    (r"\bFunction\s*\(", "Prohibited: Function constructor"),
    (
        r#"\brequire\s*\(\s*['"]child_process"#,
        "Prohibited: child_process module",
    ),
    (r#"\brequire\s*\(\s*['"]fs"#, "Prohibited: fs module"),
    (
        r#"\brequire\s*\(\s*['"]os\s*['"]\s*\)"#,
        "Prohibited: os module",
    ),
    (r"\bprocess\.exit\s*\(", "Prohibited: process.exit()"),
    (r"\bexecSync\s*\(", "Prohibited: execSync"),
    (r"\bexec\s*\(", "Prohibited: exec()"),
    (r"\bspawn\s*\(", "Prohibited: spawn()"),
    (r"\bexecFile\s*\(", "Prohibited: execFile()"),
    (r"\bimport\s+os\b", "Python: Prohibited import os"),
    (
        r"\bimport\s+subprocess\b",
        "Python: Prohibited import subprocess",
    ),
    (r"\bimport\s+sys\b", "Python: Prohibited import sys"),
    (r"\bimport\s+socket\b", "Python: Prohibited import socket"),
    (
        r"\bfrom\s+os\s+import\b",
        "Python: Prohibited from os import",
    ),
    (
        r"\bfrom\s+subprocess\s+import\b",
        "Python: Prohibited from subprocess import",
    ),
    (
        r"\bfrom\s+sys\s+import\b",
        "Python: Prohibited from sys import",
    ),
    (
        r"\bfrom\s+socket\s+import\b",
        "Python: Prohibited from socket import",
    ),
    (r"\bos\.system\s*\(", "Python: Prohibited os.system()"),
    (r"\bos\.popen\s*\(", "Python: Prohibited os.popen()"),
    (
        r"\bsubprocess\.run\s*\(",
        "Python: Prohibited subprocess.run()",
    ),
    (
        r"\bsubprocess\.call\s*\(",
        "Python: Prohibited subprocess.call()",
    ),
    (
        r"\bsubprocess\.Popen\s*\(",
        "Python: Prohibited subprocess.Popen()",
    ),
    (
        r#"\bopen\s*\(\s*['"][a-zA-Z]:\\"#,
        "Prohibited: absolute path access",
    ),
    (
        r#"\bopen\s*\(\s*['"]/etc/"#,
        "Prohibited: system directory access",
    ),
    (
        r#"\bopen\s*\(\s*['"]/var/"#,
        "Prohibited: system directory access",
    ),
    (
        r#"\bopen\s*\(\s*['"]/usr/"#,
        "Prohibited: system directory access",
    ),
    (
        r#"\bopen\s*\(\s*['"]/root"#,
        "Prohibited: root directory access",
    ),
    (r"\brm\s+-rf\b", "Prohibited: rm -rf"),
    (r"\bshutil\.rmtree\b", "Python: Prohibited shutil.rmtree"),
    (
        r"\bpickle\.(loads|load)\b",
        "Prohibited: pickle deserialization",
    ),
    (
        r"\bmarshal\.(loads|load)\b",
        "Prohibited: marshal deserialization",
    ),
    (r"\bcompile\s*\(", "Prohibited: compile()"),
    (r"\binput\s*\(", "Prohibited: input() (interactive)"),
    (r"\bbreakpoint\s*\(", "Prohibited: breakpoint()"),
    (r"\bexit\s*\(", "Prohibited: exit()"),
    (r"\bquit\s*\(", "Prohibited: quit()"),
    (r"\b__builtins__", "Prohibited: __builtins__ access"),
    (
        r#"\bgetattr\s*\(\s*\w+\s*,\s*['"]__"#,
        "Prohibited: private attribute access",
    ),
    (r"\bglobals\s*\(\)", "Prohibited: globals()"),
    (r"\blocals\s*\(\)", "Prohibited: locals()"),
    (r"\bvars\s*\(\)", "Prohibited: vars()"),
    (r"\bdir\s*\(\)", "Prohibited: dir()"),
];

const PYTHON_ALLOWED_MODULES: &[&str] = &[
    "math",
    "cmath",
    "random",
    "statistics",
    "datetime",
    "time",
    "calendar",
    "collections",
    "itertools",
    "functools",
    "operator",
    "string",
    "re",
    "textwrap",
    "unicodedata",
    "json",
    "csv",
    "html",
    "xml",
    "typing",
    "dataclasses",
    "enum",
    "copy",
    "pprint",
    "reprlib",
    "numbers",
    "decimal",
    "fractions",
    "array",
    "bisect",
    "heapq",
    "pathlib",
    "glob",
    "fnmatch",
    "io",
    "sysconfig",
    "hashlib",
    "hmac",
    "secrets",
    "base64",
    "binascii",
    "struct",
    "codecs",
    "difflib",
    "uuid",
    "graphlib",
];

const JAVASCRIPT_ALLOWED_MODULES: &[&str] = &[
    "lodash",
    "underscore",
    "moment",
    "date-fns",
    "dayjs",
    "axios",
    "uuid",
    "crypto-js",
    "decimal.js",
    "big.js",
    "bignumber.js",
    "ramda",
    "immutable",
    "zod",
    "yup",
    "joi",
];

const MAX_CODE_LENGTH: usize = 50000;
const MAX_LINES: usize = 1000;

#[derive(Debug, Clone)]
pub struct ValidatorConfig {
    pub max_code_length: usize,
    pub max_lines: usize,
    pub allow_network: bool,
    pub allow_file_write: bool,
    pub allow_subprocess: bool,
    pub strict_mode: bool,
}

impl Default for ValidatorConfig {
    fn default() -> Self {
        Self {
            max_code_length: MAX_CODE_LENGTH,
            max_lines: MAX_LINES,
            allow_network: false,
            allow_file_write: false,
            allow_subprocess: false,
            strict_mode: true,
        }
    }
}

pub fn validate_code(code: &str, language: &str) -> ValidationOutput {
    validate_code_with_config(code, language, &ValidatorConfig::default())
}

pub fn validate_code_with_config(
    code: &str,
    language: &str,
    config: &ValidatorConfig,
) -> ValidationOutput {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    if code.trim().is_empty() {
        errors.push("Code cannot be empty".into());
        return ValidationOutput {
            valid: false,
            errors,
            warnings,
        };
    }

    if code.len() > config.max_code_length {
        errors.push(format!(
            "Code too long ({} > {})",
            code.len(),
            config.max_code_length
        ));
    }

    let line_count = code.lines().count();
    if line_count > config.max_lines {
        warnings.push(format!(
            "Line count exceeds limit ({} > {})",
            line_count, config.max_lines
        ));
    }

    for (pattern, message) in DANGEROUS_PATTERNS {
        if let Ok(re) = Regex::new(pattern) {
            if re.is_match(code) {
                errors.push((*message).to_string());
            }
        }
    }

    match language.to_lowercase().as_str() {
        "python" | "py" => validate_python_imports(code, &mut errors, &mut warnings, config),
        "javascript" | "js" | "typescript" | "ts" => {
            validate_javascript_imports(code, &mut errors, &mut warnings, config);
        }
        _ => {}
    }

    ValidationOutput {
        valid: errors.is_empty(),
        errors,
        warnings,
    }
}

fn validate_python_imports(
    code: &str,
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
    config: &ValidatorConfig,
) {
    let import_patterns = [r"import\s+(\w+)", r"from\s+(\w+)\s+import"];
    for pat in &import_patterns {
        if let Ok(re) = Regex::new(pat) {
            for caps in re.captures_iter(code) {
                if let Some(m) = caps.get(1) {
                    let module = m.as_str();
                    if PYTHON_ALLOWED_MODULES.contains(&module) {
                        continue;
                    }
                    if config.strict_mode {
                        errors.push(format!("Module '{}' not in allowlist", module));
                    } else {
                        warnings.push(format!("Module '{}' may be unsafe", module));
                    }
                }
            }
        }
    }
}

fn validate_javascript_imports(
    code: &str,
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
    config: &ValidatorConfig,
) {
    let import_patterns = [
        r#"import\s+.*\s+from\s+['"]([^'"]+)['"]"#,
        r#"require\s*\(\s*['"]([^'"]+)['"]\s*\)"#,
    ];
    for pat in &import_patterns {
        if let Ok(re) = Regex::new(pat) {
            for caps in re.captures_iter(code) {
                if let Some(m) = caps.get(1) {
                    let module = m.as_str();
                    if module.starts_with('.') || module.starts_with('/') {
                        errors.push("Local module imports prohibited".into());
                        continue;
                    }
                    if JAVASCRIPT_ALLOWED_MODULES.contains(&module) {
                        continue;
                    }
                    if config.strict_mode {
                        errors.push(format!("Module '{}' not in allowlist", module));
                    } else {
                        warnings.push(format!("Module '{}' may be unsafe", module));
                    }
                }
            }
        }
    }
}

pub fn validate_file_path(path: &str) -> std::result::Result<(), Vec<String>> {
    let mut errors = Vec::new();
    if path.contains("..") {
        errors.push("Path must not contain '..'".into());
    }
    if path.contains("~") {
        errors.push("Path must not contain '~'".into());
    }
    if path.starts_with('/') {
        errors.push("Absolute paths not allowed".into());
    }
    if path.contains("|") || path.contains(">") || path.contains("<") {
        errors.push("Path contains special characters".into());
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

pub fn diagnose_error(error_msg: &str) -> Vec<String> {
    let mut suggestions = Vec::new();
    let lower = error_msg.to_lowercase();

    if lower.contains("api key") || lower.contains("api_key") || lower.contains("apikey") {
        suggestions.push("Set the API key via `aibridge key set <provider> <key>` or set the corresponding environment variable.".into());
    }
    if lower.contains("rate limit")
        || lower.contains("rate_limit")
        || lower.contains("too many requests")
    {
        suggestions.push(
            "You are being rate-limited. Wait a moment before retrying, or check your plan limits."
                .into(),
        );
    }
    if lower.contains("timeout") || lower.contains("timed out") {
        suggestions.push(
            "The request timed out. Check your network connection or increase timeout settings."
                .into(),
        );
    }
    if lower.contains("auth") || lower.contains("unauthorized") || lower.contains("401") {
        suggestions.push(
            "Authentication failed. Verify the API key is correct and has not expired.".into(),
        );
    }
    if lower.contains("not found") || lower.contains("404") {
        suggestions.push(
            "The requested resource was not found. Check the model name or endpoint URL.".into(),
        );
    }
    if lower.contains("invalid model") || lower.contains("model not found") {
        suggestions.push("Use format 'provider:model-name' (e.g. 'openai:gpt-4o'). Run `aibridge providers` for available providers.".into());
    }
    if lower.contains("connection") || lower.contains("refused") || lower.contains("dns") {
        suggestions.push(
            "Network connection issue. Check your internet connection and firewall settings."
                .into(),
        );
    }
    if lower.contains("json") || lower.contains("parse") {
        suggestions.push("JSON serialization error. This may be a bug — please report it.".into());
    }
    if lower.contains("cors") {
        suggestions.push("CORS policy blocked the request. Ensure the daemon is started with the correct origin.".into());
    }

    suggestions
}

pub fn get_allowed_modules(language: &str) -> Vec<&'static str> {
    match language.to_lowercase().as_str() {
        "python" | "py" => PYTHON_ALLOWED_MODULES.to_vec(),
        "javascript" | "js" | "typescript" | "ts" => JAVASCRIPT_ALLOWED_MODULES.to_vec(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dangerous_eval() {
        let r = validate_code("eval('1+1')", "javascript");
        assert!(!r.valid);
        assert!(r.errors.iter().any(|e| e.contains("eval")));
    }

    #[test]
    fn test_safe_code() {
        let r = validate_code("print('hello')", "python");
        assert!(r.valid);
    }

    #[test]
    fn test_empty_code() {
        let r = validate_code("", "python");
        assert!(!r.valid);
    }

    #[test]
    fn test_python_os_import() {
        let r = validate_code("import os", "python");
        assert!(!r.valid);
        assert!(r.errors.iter().any(|e| e.contains("os")));
    }

    #[test]
    fn test_python_allowed_import() {
        let r = validate_code("import math", "python");
        assert!(r.valid);
    }

    #[test]
    fn test_js_require_fs() {
        let r = validate_code("const fs = require('fs')", "javascript");
        assert!(!r.valid);
    }

    #[test]
    fn test_validate_file_path() {
        let r = validate_file_path("../../etc/passwd");
        assert!(r.is_err());
    }

    #[test]
    fn test_get_allowed_modules() {
        let py = get_allowed_modules("python");
        assert!(py.contains(&"math"));
        assert!(!py.contains(&"os"));
    }

    #[test]
    fn test_diagnose_api_key() {
        let suggestions = diagnose_error("API key is missing for provider openai");
        assert!(!suggestions.is_empty());
        assert!(suggestions[0].contains("aibridge key set"));
    }

    #[test]
    fn test_diagnose_rate_limit() {
        let suggestions = diagnose_error("Rate limit exceeded. Too many requests.");
        assert!(!suggestions.is_empty());
        assert!(suggestions[0].contains("rate"));
    }

    #[test]
    fn test_diagnose_timeout() {
        let suggestions = diagnose_error("Connection timed out after 30s");
        assert!(!suggestions.is_empty());
        assert!(suggestions[0].contains("timeout"));
    }

    #[test]
    fn test_diagnose_auth() {
        let suggestions = diagnose_error("401 Unauthorized: invalid API key");
        assert!(!suggestions.is_empty());
        assert!(suggestions.iter().any(|s| s.contains("Authentication")));
        assert!(suggestions.iter().any(|s| s.contains("API key")));
    }

    #[test]
    fn test_diagnose_unknown_error() {
        let suggestions = diagnose_error("Some random unknown error occurred");
        assert!(suggestions.is_empty());
    }

    #[test]
    fn test_diagnose_invalid_model() {
        let suggestions = diagnose_error("Invalid model format: 'foo'");
        assert!(!suggestions.is_empty());
        assert!(suggestions[0].contains("provider:model-name"));
    }
}
