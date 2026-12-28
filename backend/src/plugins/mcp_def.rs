//! Định nghĩa gốc của một MCP trong `plugins/<id>/<sha>/`: băm để duyệt và phân tích biến.

use super::mcp_vars::{names, unpinned_npx, env_name, ROOT};
use super::{manifest_mcp, store, McpPreview};
use crate::config::AppConfig;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Def {
    /// `None` khi không đọc được định nghĩa; không bao giờ khớp hash đã duyệt.
    pub hash: Option<String>,
    pub root: PathBuf,
    pub command: String,
    pub url: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub required: Vec<String>,
    pub unpinned_npx: bool,
    pub reason: Option<String>,
}

fn json_at(root: &Path, path: &str) -> Option<Value> {
    let file = std::fs::canonicalize(root.join(path)).ok()?;
    if !file.starts_with(root) || std::fs::metadata(&file).ok()?.len() > crate::skills::check::MAX_BYTES as u64 { return None; }
    serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

fn raw(root: &Path, m: &McpPreview) -> Option<Value> {
    if m.source == "plugin.json" {
        let meta = [".claude-plugin/plugin.json", "plugin.json"].iter().find_map(|p| json_at(root, p));
        if let Some(v) = meta.as_ref().and_then(|v| v.get("mcpServers")?.get(&m.name)) { return Some(v.clone()); }
    }
    if !manifest_mcp::FILES.contains(&m.source.as_str()) && !super::tree::safe_path(&m.source) { return None; }
    let v = json_at(root, &m.source)?;
    v.get("mcpServers").filter(|x| x.is_object()).unwrap_or(&v).get(&m.name).cloned()
}

fn text(v: &Value) -> String { v.as_str().map_or_else(|| v.to_string(), String::from) }
fn pairs(v: &Value, field: &str) -> Vec<(String, String)> {
    v.get(field).and_then(Value::as_object).map(|o: &Map<String, Value>| o.iter().map(|(k, v)| (k.clone(), text(v))).collect()).unwrap_or_default()
}

/// Chuỗi trỏ vào tệp đi kèm plugin (nội dung đổi theo commit).
fn local(root: &Path, s: &str) -> bool {
    if s.contains("://") { return false; }
    let pathlike = s.contains('/') && !s.starts_with(['/', '-', '@']);
    s.contains("./") || pathlike || (!s.is_empty() && !s.starts_with(['/', '-']) && root.join(s).is_file())
}

fn hash(d: &Def, v: &Value, sha: &str) -> String {
    let whole = v.to_string();
    let mut parts = [&d.command, &d.url].into_iter().chain(&d.args);
    let bound = whole.contains("${CLAUDE_PLUGIN_ROOT}") || parts.any(|s| local(&d.root, s));
    hex::encode(Sha256::digest(if bound { format!("{whole}|{sha}") } else { whole }))
}

fn check(d: &mut Def, kind: Option<&str>) -> Result<(), String> {
    if kind == Some("sse") { return Err("Chưa hỗ trợ MCP kiểu SSE".into()); }
    if d.command.is_empty() && !(d.url.starts_with("https://") || d.url.starts_with("http://")) { return Err("URL không hợp lệ".into()); }
    for s in [&d.command, &d.url].into_iter().chain(&d.args) {
        let found = names(s).ok_or("Cú pháp biến chưa hỗ trợ trong command/args/url")?;
        if let Some(n) = found.iter().find(|n| *n != ROOT) {
            return Err(format!("Chưa hỗ trợ biến ${{{n}}} trong command/args/url"));
        }
    }
    for (_, v) in d.env.iter().chain(&d.headers) {
        let found = names(v).ok_or("Cú pháp biến chưa hỗ trợ trong env/headers")?;
        d.required.extend(found.into_iter().filter(|n| n != ROOT));
    }
    d.required.sort();
    d.required.dedup();
    let header = |h: &str| !h.is_empty() && h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !d.env.iter().all(|(k, _)| env_name(k)) || !d.headers.iter().all(|(k, v)| header(k) && !v.chars().any(char::is_control)) {
        return Err("Tên env hoặc header không hợp lệ".into());
    }
    let relative = d.command.contains('/') && !d.command.starts_with('/') && !d.command.contains("${");
    if relative && super::mcp_build::bundled(&d.root, &d.command).is_none() {
        return Err("Lệnh dùng đường dẫn tương đối không nằm trong plugin".into());
    }
    Ok(())
}

pub fn load(cfg: &AppConfig, id: &str, sha: &str, m: &McpPreview) -> Def {
    let broken = || Def { reason: Some("Không đọc được định nghĩa MCP".into()), ..Default::default() };
    if !super::skills::valid_slug(id) || sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) { return broken(); }
    let Ok(root) = std::fs::canonicalize(store::version_dir(cfg, id, sha)) else { return broken() };
    let Some(v) = raw(&root, m) else { return broken() };
    let field = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let command = field("command");
    let mut d = Def {
        root, url: if command.is_empty() { field("url") } else { String::new() }, command,
        args: v.get("args").and_then(Value::as_array).into_iter().flatten().map(text).collect(),
        ..Default::default()
    };
    if d.command.is_empty() { d.headers = pairs(&v, "headers"); } else { d.env = pairs(&v, "env"); }
    d.hash = Some(hash(&d, &v, sha));
    d.unpinned_npx = unpinned_npx(&d.command, &d.args);
    d.reason = check(&mut d, v.get("type").and_then(Value::as_str)).err();
    d
}
