//! Đọc phiên claude (`projects/`) và codex (`sessions/`).

use super::{is_uuid, mtime, size_of, Conversation};
use crate::config::AppConfig;
use crate::session::context_size::{of_claude, of_codex};
use crate::workspace::discovery::WorkspaceInfo;
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

pub fn project_of(cwd: &str, projects: &[WorkspaceInfo]) -> Option<String> {
    projects.iter().filter(|p| Path::new(cwd).starts_with(&p.dir))
        .max_by_key(|p| p.dir.as_os_str().len()).map(|p| p.id.clone())
}

fn lines(path: &Path) -> impl Iterator<Item = Value> {
    File::open(path).ok().into_iter()
        .flat_map(|f| BufReader::new(f).split(b'\n').map_while(Result::ok))
        .filter_map(|l| serde_json::from_slice(&l).ok())
}

fn clip(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect()
}

/// Thư mục đầu tiên là `cwd`; các thư mục khác phiên từng chuyển tới được giữ trong `uris`.
fn note_cwd(c: &str, cwd: &mut String, others: &mut Vec<String>) {
    if cwd.is_empty() {
        *cwd = c.into();
    } else if c != cwd && !others.iter().any(|o| o == c) {
        others.push(c.into());
    }
}

fn num(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(Value::as_i64).unwrap_or(0)
}

pub fn scan_claude(config: &AppConfig, projects: &[WorkspaceInfo]) -> Vec<Conversation> {
    let mut out = Vec::new();
    for dir in entries(&config.claude_home.join("projects")) {
        for file in entries(&dir).into_iter().filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "jsonl")) {
            let Some(id) = file.file_stem().and_then(|s| s.to_str()).filter(|s| is_uuid(s)) else { continue };
            let (mut title, mut prompt, mut cwd) = (String::new(), String::new(), String::new());
            let mut uris: Vec<String> = Vec::new();
            let mut usage: HashMap<String, i64> = HashMap::new();
            let mut context_tokens = None;
            for v in lines(&file) {
                context_tokens = of_claude(&v).or(context_tokens);
                if let Some(c) = v.get("cwd").and_then(Value::as_str) { note_cwd(c, &mut cwd, &mut uris); }
                if let Some(t) = v.get("customTitle").or_else(|| v.get("aiTitle")).and_then(Value::as_str) { title = clip(t); }
                if let Some(t) = v.get("lastPrompt").and_then(Value::as_str) { prompt = clip(t); }
                if let (Some(mid), Some(u)) = (v.pointer("/message/id").and_then(Value::as_str), v.pointer("/message/usage")) {
                    usage.insert(mid.into(), num(u, "input_tokens") + num(u, "output_tokens") + num(u, "cache_creation_input_tokens"));
                }
            }
            let mut paths = vec![file.clone(), dir.join(id), config.claude_home.join("file-history").join(id),
                config.claude_home.join("session-env").join(id)];
            paths.retain(|p| fs::symlink_metadata(p).is_ok_and(|m| !m.file_type().is_symlink()));
            out.push(Conversation {
                cli: "claude".into(), native_id: id.into(), project: project_of(&cwd, projects), cwd: (!cwd.is_empty()).then(|| cwd.clone()), uris,
                title: [title, prompt, id.to_string()].into_iter().find(|s| !s.is_empty()).unwrap_or_default(),
                modified_at: mtime(&file), bytes: paths.iter().map(|p| size_of(p)).sum(),
                tokens: (!usage.is_empty()).then(|| usage.values().sum()), context_tokens, paths, ..Conversation::default()
            });
        }
    }
    out
}

pub fn scan_codex(config: &AppConfig, projects: &[WorkspaceInfo]) -> Vec<Conversation> {
    let mut files = Vec::new();
    walk(&config.codex_home.join("sessions"), 0, &mut files);
    files.into_iter().filter_map(|file| {
        let (mut id, mut cwd, mut title, mut tokens) = (String::new(), String::new(), String::new(), None);
        let mut context_tokens = None;
        let mut uris: Vec<String> = Vec::new();
        for v in lines(&file) {
            context_tokens = of_codex(&v).or(context_tokens);
            let Some(p) = v.get("payload") else { continue };
            if v["type"] == "turn_context" {
                if let Some(c) = p.get("cwd").and_then(Value::as_str) { note_cwd(c, &mut cwd, &mut uris); }
            }
            if v["type"] == "session_meta" {
                id = p.get("id").and_then(Value::as_str).unwrap_or("").into();
                note_cwd(p.get("cwd").and_then(Value::as_str).unwrap_or(""), &mut cwd, &mut uris);
            } else if p["type"] == "user_message" && title.is_empty() {
                title = clip(p.get("message").and_then(Value::as_str).unwrap_or(""));
            } else if let Some(u) = p.pointer("/info/total_token_usage") {
                tokens = Some((num(u, "input_tokens") - num(u, "cached_input_tokens")).max(0) + num(u, "output_tokens"));
            }
        }
        is_uuid(&id).then(|| Conversation {
            cli: "codex".into(), project: project_of(&cwd, projects), cwd: (!cwd.is_empty()).then(|| cwd.clone()), uris, modified_at: mtime(&file), bytes: size_of(&file),
            title: if title.is_empty() { id.clone() } else { title }, native_id: id, tokens, context_tokens, paths: vec![file], ..Conversation::default()
        })
    }).collect()
}

/// Ngữ cảnh ở lần gọi model gần nhất của một phiên codex.
pub fn codex_context(sessions_dir: &Path, native_id: &str) -> Option<i64> {
    lines(&codex_file(sessions_dir, native_id)?).filter_map(|v| of_codex(&v)).last()
}

/// Cửa sổ ngữ cảnh codex tự ghi trong tệp phiên (kèm số token, hoặc lúc mở lượt).
pub fn codex_window(sessions_dir: &Path, native_id: &str) -> Option<i64> {
    lines(&codex_file(sessions_dir, native_id)?).filter_map(|v| {
        ["/payload/info/model_context_window", "/payload/model_context_window"].iter()
            .find_map(|p| v.pointer(p).and_then(Value::as_i64)).filter(|n| *n > 0)
    }).last()
}

fn codex_file(sessions_dir: &Path, native_id: &str) -> Option<PathBuf> {
    let mut files = Vec::new();
    walk(sessions_dir, 0, &mut files);
    let tail = format!("-{native_id}.jsonl");
    files.into_iter().filter(|p| p.to_string_lossy().ends_with(&tail)).max_by_key(|p| mtime(p))
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir).map(|rd| rd.flatten().filter(|e| e.file_type().is_ok_and(|t| !t.is_symlink())).map(|e| e.path()).collect()).unwrap_or_default()
}

fn walk(dir: &Path, depth: usize, acc: &mut Vec<PathBuf>) {
    for p in entries(dir) {
        if p.is_dir() && depth < 4 {
            walk(&p, depth + 1, acc);
        } else if p.extension().is_some_and(|e| e == "jsonl") {
            acc.push(p);
        }
    }
}
