//! Trích vài lượt mới nhất của một hội thoại để người dùng nhận ra trước khi xoá.

use super::delete::contained;
use super::{agy_home, Conversation};
use crate::config::AppConfig;
use serde::Serialize;
use serde_json::Value;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const LATEST: usize = 4;
const MAX_CHARS: usize = 300;
const CHUNK: u64 = 64 * 1024;
const MAX_WINDOW: u64 = 4 * 1024 * 1024;

#[derive(Debug, Serialize)]
pub struct Line { pub role: &'static str, pub text: String }

#[derive(Debug, Serialize)]
pub struct Preview { pub messages: Vec<Line> }

pub fn transcript_path(config: &AppConfig, native_id: &str) -> PathBuf {
    agy_home(config).join("brain").join(native_id).join(".system_generated/logs/transcript.jsonl")
}

pub fn read(config: &AppConfig, c: &Conversation) -> Preview {
    let (root, path) = match c.cli.as_str() {
        "agy" => (agy_home(config), Some(transcript_path(config, &c.native_id))),
        "claude" => (config.claude_home.clone(), c.paths.first().cloned()),
        _ => (config.codex_home.clone(), c.paths.first().cloned()),
    };
    let messages = path.filter(|p| contained(&root, p)).map(|p| latest(&p, &c.cli)).unwrap_or_default();
    Preview { messages }
}

/// Đọc ngược từ cuối tệp, mở rộng dần cho tới khi đủ lượt hoặc chạm trần.
fn latest(path: &Path, cli: &str) -> Vec<Line> {
    let Ok(mut file) = File::open(path) else { return Vec::new() };
    let len = file.metadata().map_or(0, |m| m.len());
    let mut window = CHUNK;
    loop {
        let start = len.saturating_sub(window);
        let mut buf = Vec::new();
        if file.seek(SeekFrom::Start(start)).is_err() || (&mut file).take(len - start).read_to_end(&mut buf).is_err() {
            return Vec::new();
        }
        // Dòng đầu của cửa sổ có thể bị cắt dở: JSON hỏng nên tự bị bỏ qua.
        let mut found: Vec<Line> = buf.split(|b| *b == b'\n').rev()
            .filter_map(|l| serde_json::from_slice::<Value>(l).ok())
            .filter_map(|v| {
                let (role, raw) = extract(&v, cli)?;
                Some(Line { role, text: clean(role, &raw)? })
            })
            .take(LATEST).collect();
        if found.len() == LATEST || start == 0 || window >= MAX_WINDOW {
            found.reverse();
            return found;
        }
        window *= 4;
    }
}

fn blocks(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        _ => content.as_array().into_iter().flatten()
            .filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n"),
    }
}

fn extract(v: &Value, cli: &str) -> Option<(&'static str, String)> {
    match cli {
        "agy" => {
            let role = match v["type"].as_str()? { "USER_INPUT" => "user", "PLANNER_RESPONSE" => "assistant", _ => return None };
            Some((role, blocks(&v["content"])))
        }
        "claude" => {
            let role = match v["type"].as_str()? { "user" => "user", "assistant" => "assistant", _ => return None };
            if v["isMeta"] == true || v["isSidechain"] == true {
                return None;
            }
            Some((role, blocks(&v["message"]["content"])))
        }
        _ => {
            let p = &v["payload"];
            if p["type"] != "message" {
                return None;
            }
            let role = match p["role"].as_str()? { "user" => "user", "assistant" => "assistant", _ => return None };
            Some((role, blocks(&p["content"])))
        }
    }
}

/// Bỏ phần ngữ cảnh máy chèn, giữ lại điều người dùng thực sự viết.
fn clean(role: &str, raw: &str) -> Option<String> {
    let mut text = raw;
    if role == "user" {
        if let Some((_, rest)) = text.split_once("<USER_REQUEST>") {
            text = rest.split("</USER_REQUEST>").next().unwrap_or(rest);
        }
        if let Some((_, rest)) = text.rsplit_once("[Yêu cầu hiện tại]") {
            text = rest;
        } else if text.trim_start().starts_with('<') {
            return None;
        }
    }
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let mut out: String = text.chars().take(MAX_CHARS).collect();
    if out.len() < text.len() {
        out.push('…');
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text_of(v: Value, cli: &str) -> Option<(&'static str, String)> {
        extract(&v, cli).and_then(|(role, raw)| clean(role, &raw).map(|t| (role, t)))
    }

    #[test]
    fn reads_claude_and_codex_messages_and_skips_injected_context() {
        let claude = |c: Value| json!({ "type": "user", "message": { "content": c } });
        assert_eq!(text_of(claude(json!("chào")), "claude"), Some(("user", "chào".into())));
        assert_eq!(text_of(claude(json!([{ "type": "tool_result", "content": "x" }])), "claude"), None);
        assert_eq!(text_of(claude(json!("<system-reminder>x")), "claude"), None);
        let codex = |role: &str, t: &str| json!({ "payload": { "type": "message", "role": role, "content": [{ "text": t }] } });
        assert_eq!(text_of(codex("assistant", "xong"), "codex"), Some(("assistant", "xong".into())));
        assert_eq!(text_of(codex("developer", "luật"), "codex"), None);
        assert_eq!(text_of(codex("user", &"a".repeat(700)), "codex").unwrap().1.chars().count(), MAX_CHARS + 1);
    }
}
