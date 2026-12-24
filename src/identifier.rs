use regex::Regex;

#[derive(Debug, Clone, PartialEq)]
pub enum CodeBlockType {
    Backend,
    Frontend,
    Patch,
    Other(String),
}

impl CodeBlockType {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "backend" => Some(Self::Backend),
            "frontend" => Some(Self::Frontend),
            "patch" => Some(Self::Patch),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParsedCodeBlock {
    pub block_type: CodeBlockType,
    pub code: String,
    pub language: Option<String>,
    pub start_index: usize,
    pub end_index: usize,
}

#[derive(Debug, Clone)]
pub struct ParseResult {
    pub blocks: Vec<ParsedCodeBlock>,
    pub has_executable: bool,
    pub stop_reason: Option<CodeBlockType>,
}

const MARKDOWN_CODE_BLOCK_PATTERN: &str = r"```(\w*)\s*\n([\s\S]*?)\n```";

const IDENTIFIER_PATTERNS: &[(&str, &str)] = &[
    (
        "backend",
        r#"<backend\s+lang\s*=\s*"(\w+)"\s*>\s*([\s\S]*?)\s*</backend>"#,
    ),
    ("backend", r"<backend>\s*([\s\S]*?)\s*</backend>"),
    (
        "frontend",
        r#"<frontend\s+lang\s*=\s*"(\w+)"\s*>\s*([\s\S]*?)\s*</frontend>"#,
    ),
    ("frontend", r"<frontend>\s*([\s\S]*?)\s*</frontend>"),
    ("patch", r"<patch>\s*([\s\S]*?)\s*</patch>"),
    (
        "execute",
        r#"<execute\s+lang\s*=\s*"(\w+)"\s*>\s*([\s\S]*?)\s*</execute>"#,
    ),
    (
        "run",
        r#"<run\s+lang\s*=\s*"(\w+)"\s*>\s*([\s\S]*?)\s*</run>"#,
    ),
];

const LANGUAGE_MAP: &[(&str, CodeBlockType)] = &[
    ("python", CodeBlockType::Backend),
    ("javascript", CodeBlockType::Backend),
    ("js", CodeBlockType::Backend),
    ("typescript", CodeBlockType::Backend),
    ("ts", CodeBlockType::Backend),
    ("html", CodeBlockType::Frontend),
    ("css", CodeBlockType::Frontend),
    ("sql", CodeBlockType::Backend),
    ("bash", CodeBlockType::Backend),
    ("shell", CodeBlockType::Backend),
];

fn map_language(lang: &str) -> CodeBlockType {
    for (k, v) in LANGUAGE_MAP {
        if lang.eq_ignore_ascii_case(k) {
            return v.clone();
        }
    }
    CodeBlockType::Other(lang.to_string())
}

pub fn parse_identifiers(text: &str) -> ParseResult {
    let mut blocks = Vec::new();
    let mut has_executable = false;
    let mut stop_reason: Option<CodeBlockType> = None;

    if let Ok(re) = Regex::new(MARKDOWN_CODE_BLOCK_PATTERN) {
        for caps in re.captures_iter(text) {
            if let (Some(lang_m), Some(code_m)) = (caps.get(1), caps.get(2)) {
                let lang = lang_m.as_str().trim().to_lowercase();
                let code = code_m.as_str().trim().to_string();
                if code.is_empty() {
                    continue;
                }
                let block_type = map_language(&lang);
                blocks.push(ParsedCodeBlock {
                    block_type: block_type.clone(),
                    code,
                    language: if lang.is_empty() { None } else { Some(lang) },
                    start_index: lang_m.start(),
                    end_index: code_m.end(),
                });
                if matches!(block_type, CodeBlockType::Backend | CodeBlockType::Frontend) {
                    has_executable = true;
                    stop_reason = Some(block_type);
                }
            }
        }
    }

    for (type_name, pattern) in IDENTIFIER_PATTERNS {
        if let Ok(re) = Regex::new(pattern) {
            for caps in re.captures_iter(text) {
                let (code, language) = if caps.len() > 2 {
                    (
                        caps.get(2).map(|m| m.as_str().trim().to_string()),
                        caps.get(1).map(|m| m.as_str().trim().to_string()),
                    )
                } else {
                    (caps.get(1).map(|m| m.as_str().trim().to_string()), None)
                };
                if let Some(code_content) = code {
                    if code_content.is_empty() {
                        continue;
                    }
                    let bt = CodeBlockType::from_str(type_name)
                        .unwrap_or_else(|| CodeBlockType::Other((*type_name).to_string()));
                    blocks.push(ParsedCodeBlock {
                        block_type: bt.clone(),
                        code: code_content,
                        language,
                        start_index: caps.get(0).unwrap().start(),
                        end_index: caps.get(0).unwrap().end(),
                    });
                    if matches!(bt, CodeBlockType::Backend | CodeBlockType::Frontend) {
                        has_executable = true;
                        stop_reason = Some(bt);
                    }
                }
            }
        }
    }

    blocks.sort_by_key(|b| b.start_index);

    ParseResult {
        blocks,
        has_executable,
        stop_reason,
    }
}

pub fn detect_executable_in_stream(accumulated: &str) -> Option<CodeBlockType> {
    for (lang, bt) in &[
        ("python", CodeBlockType::Backend),
        ("javascript", CodeBlockType::Backend),
        ("html", CodeBlockType::Frontend),
        ("css", CodeBlockType::Frontend),
    ] {
        let open = format!("```{}", lang);
        if accumulated.contains(&open) {
            let count = accumulated.matches("```").count();
            if count % 2 == 1 {
                return Some(bt.clone());
            }
        }
    }

    let tags: &[(&str, CodeBlockType)] = &[
        ("<backend", CodeBlockType::Backend),
        ("<frontend", CodeBlockType::Frontend),
        ("<execute", CodeBlockType::Backend),
        ("<run", CodeBlockType::Backend),
        ("<patch", CodeBlockType::Patch),
    ];
    for (tag, bt) in tags {
        if accumulated.contains(tag) {
            if let Ok(open_re) = Regex::new(regex::escape(tag).as_str()) {
                let close = tag.replace('<', "</");
                if let Ok(close_re) = Regex::new(&regex::escape(&close)) {
                    let open_count = open_re.find_iter(accumulated).count();
                    let close_count = close_re.find_iter(accumulated).count();
                    if open_count > close_count {
                        return Some(bt.clone());
                    }
                }
            }
        }
    }
    None
}

pub fn strip_identifiers(text: &str) -> String {
    let mut result = text.to_string();
    if let Ok(re) = Regex::new(MARKDOWN_CODE_BLOCK_PATTERN) {
        result = re.replace_all(&result, "$2").to_string();
    }
    for (_, pattern) in IDENTIFIER_PATTERNS {
        if let Ok(re) = Regex::new(pattern) {
            let caps_len = re.captures_len();
            if caps_len == 3 {
                result = re.replace_all(&result, "$2").to_string();
            } else if caps_len == 2 {
                result = re.replace_all(&result, "$1").to_string();
            } else {
                result = re.replace_all(&result, "").to_string();
            }
        }
    }
    result.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_markdown_python() {
        let text = "text\n```python\nprint('hello')\n```\nmore text";
        let r = parse_identifiers(text);
        assert_eq!(r.blocks.len(), 1);
        assert_eq!(r.blocks[0].code, "print('hello')");
        assert_eq!(r.blocks[0].language, Some("python".into()));
        assert!(r.has_executable);
    }

    #[test]
    fn test_parse_markdown_html() {
        let text = "```html\n<div>Hello</div>\n```";
        let r = parse_identifiers(text);
        assert_eq!(r.blocks.len(), 1);
        assert_eq!(r.blocks[0].block_type, CodeBlockType::Frontend);
    }

    #[test]
    fn test_parse_tag_backend() {
        let text = "<backend lang=\"python\">\nprint('hi')\n</backend>";
        let r = parse_identifiers(text);
        assert_eq!(r.blocks.len(), 1);
        assert_eq!(r.blocks[0].block_type, CodeBlockType::Backend);
    }

    #[test]
    fn test_parse_multiple() {
        let text = "```python\na\n```\n<backend>b</backend>\n<frontend>c</frontend>";
        let r = parse_identifiers(text);
        assert_eq!(r.blocks.len(), 3);
    }

    #[test]
    fn test_detect_stream() {
        let r = detect_executable_in_stream("code\n```python\nprint('hello')\n");
        assert_eq!(r, Some(CodeBlockType::Backend));
    }

    #[test]
    fn test_strip() {
        let text = "```python\nprint('hello')\n```\n<backend>code</backend>";
        let r = strip_identifiers(text);
        assert_eq!(r, "print('hello')\ncode");
    }
}
