//! MCP khai trong `.mcp.json`, `mcp.json` hoặc `plugin.json` (dạng bọc `mcpServers` hay phẳng) cho bản xem trước.

use super::manifest::{has, read};
use super::tree::{safe_path, Tree};
use super::McpPreview;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

pub(super) const FILES: [&str; 4] = [".mcp.json", "mcp.json", "plugin.json", ".claude-plugin/plugin.json"];

pub(super) fn plugin_json(root: &Path, tree: &Tree) -> Option<Value> {
    [".claude-plugin/plugin.json", "plugin.json"].iter()
        .find_map(|p| serde_json::from_str(&read(root, tree, p)?).ok())
}

fn keys(v: &Value, field: &str) -> Vec<String> {
    v.get(field).and_then(Value::as_object).map(|o| o.keys().cloned().collect()).unwrap_or_default()
}

fn servers(map: &Map<String, Value>, source: &str, out: &mut Vec<McpPreview>) {
    for (name, v) in map {
        let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let (command, url) = (text("command"), text("url"));
        if (command.is_empty() && url.is_empty()) || out.iter().any(|m| &m.name == name) { continue; }
        let args = v.get("args").and_then(Value::as_array).into_iter().flatten()
            .map(|a| a.as_str().map_or_else(|| a.to_string(), String::from)).collect();
        out.push(McpPreview {
            name: name.clone(), kind: if command.is_empty() { "http" } else { "stdio" }.into(),
            command, args, url, env_keys: keys(v, "env"), header_keys: keys(v, "headers"),
            source: source.to_string(), digest: hex::encode(Sha256::digest(v.to_string())),
        });
    }
}

fn file(root: &Path, tree: &Tree, path: &str, out: &mut Vec<McpPreview>, ignored: &mut Vec<String>) {
    if !has(tree, path) { return; }
    let parsed: Option<Value> = read(root, tree, path).and_then(|s| serde_json::from_str(&s).ok());
    match parsed.as_ref().and_then(Value::as_object) {
        Some(o) => servers(o.get("mcpServers").and_then(Value::as_object).unwrap_or(o), path, out),
        None => ignored.push(format!("{path} (JSON không hợp lệ)")),
    }
}

pub(super) fn collect(root: &Path, tree: &Tree, meta: Option<&Value>, ignored: &mut Vec<String>) -> Vec<McpPreview> {
    let mut out = Vec::new();
    for path in [".mcp.json", "mcp.json"] { file(root, tree, path, &mut out, ignored); }
    match meta.and_then(|m| m.get("mcpServers")) {
        Some(Value::Object(o)) => servers(o, "plugin.json", &mut out),
        Some(Value::String(p)) => {
            let p = p.strip_prefix("./").unwrap_or(p);
            if safe_path(p) && has(tree, p) { file(root, tree, p, &mut out, ignored); }
            else { ignored.push("mcpServers trong plugin.json (đường dẫn không hợp lệ)".into()); }
        }
        _ => {}
    }
    out
}
