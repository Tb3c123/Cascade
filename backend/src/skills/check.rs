//! Kiểm tra tĩnh một `SKILL.md`: frontmatter, dung lượng và phần chỉ Claude hiểu.

use serde::Serialize;
use serde_yaml::Value;

pub const MAX_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, Serialize)]
pub struct Compat {
    pub valid: bool,
    pub warnings: Vec<String>,
    /// Phần chỉ Claude hiểu; không lặp lại trong `warnings`.
    pub claude_only: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Info {
    pub name: String,
    pub description: String,
    pub compat: Compat,
}

/// Khối YAML giữa hai dòng `---` ở đầu tệp.
fn frontmatter(content: &str) -> Option<String> {
    let mut lines = content.trim_start_matches('\u{feff}').lines();
    if lines.next()?.trim_end() != "---" { return None; }
    let mut yaml = String::new();
    for line in lines {
        if line.trim_end() == "---" { return Some(yaml); }
        yaml.push_str(line);
        yaml.push('\n');
    }
    None
}

pub fn inspect(content: &str) -> Info {
    let mut warnings = Vec::new();
    let small = content.len() <= MAX_BYTES;
    if !small { warnings.push("Tệp vượt 256 KB.".to_string()); }
    let yaml = frontmatter(content).filter(|_| small).and_then(|y| serde_yaml::from_str::<Value>(&y).ok());
    if yaml.is_none() && small { warnings.push("Thiếu hoặc sai frontmatter YAML giữa hai dòng `---`.".to_string()); }
    let yaml = yaml.unwrap_or(Value::Null);
    let text = |key: &str| yaml.get(key).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let (name, description) = (text("name"), text("description"));
    for (key, value) in [("name", &name), ("description", &description)] {
        if value.is_empty() { warnings.push(format!("Frontmatter thiếu `{key}`.")); }
    }
    let valid = small && !name.is_empty() && !description.is_empty();
    let claude = [
        (yaml.get("allowed-tools").is_some(), "`allowed-tools` chỉ Claude áp dụng; agy và codex bỏ qua."),
        (content.contains("$ARGUMENTS"), "`$ARGUMENTS` chỉ Claude thay thế; agy và codex đọc nguyên văn."),
        (text("context") == "fork", "`context: fork` chỉ Claude hỗ trợ."),
    ];
    let claude_only = claude.iter().filter(|(hit, _)| *hit).map(|(_, why)| why.to_string()).collect();
    Info { name, description, compat: Compat { valid, warnings, claude_only } }
}
