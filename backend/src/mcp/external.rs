//! Quét chỉ đọc các MCP cài ngoài Cascade: `~/.claude.json`, `$CODEX_HOME/config.toml`, `agy mcp list`.
//! Chỉ trả tên, kiểu, CLI và nguồn rút gọn (URL bỏ query/userinfo, lệnh không kèm tham số): không bao giờ trả khóa hay env.

use crate::config::AppConfig;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

/// Server Cascade tự gắn ở mỗi lượt chạy, không tính là cài ngoài.
const MANAGED: [&str; 2] = ["cascade_context", "mcp-stitch"];

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct External {
    pub name: String,
    pub kind: String,
    pub clis: Vec<String>,
    pub source: String,
}

/// URL bỏ `user:pass@`, `?query`, `#frag`; lệnh chỉ giữ tên chương trình. Tối đa 80 ký tự.
pub fn short_source(kind: &str, raw: &str) -> String {
    let raw = raw.trim();
    let s = if kind == "stdio" {
        raw.split_whitespace().next().unwrap_or("").to_string()
    } else {
        let cut = raw.split(['?', '#']).next().unwrap_or("");
        match cut.split_once("://") {
            Some((scheme, rest)) => {
                let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
                let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
                if path.is_empty() { format!("{scheme}://{host}") } else { format!("{scheme}://{host}/{path}") }
            }
            None => cut.to_string(),
        }
    };
    if s.chars().count() > 80 { format!("{}…", s.chars().take(79).collect::<String>()) } else { s }
}

fn push(out: &mut BTreeMap<String, External>, cli: &str, name: &str, kind: &str, raw: &str) {
    if name.is_empty() || MANAGED.contains(&name) { return; }
    let e = out.entry(name.to_string()).or_insert_with(|| External {
        name: name.to_string(), kind: kind.to_string(), clis: vec![], source: short_source(kind, raw),
    });
    if !e.clis.iter().any(|c| c == cli) { e.clis.push(cli.to_string()); }
}

pub fn parse_claude(v: &Value, out: &mut BTreeMap<String, External>) {
    let mut maps: Vec<&Value> = vec![&v["mcpServers"]];
    if let Some(p) = v["projects"].as_object() { maps.extend(p.values().map(|x| &x["mcpServers"])); }
    for (name, s) in maps.into_iter().filter_map(Value::as_object).flatten() {
        let url = s["url"].as_str();
        let kind = if url.is_some() { "http" } else { "stdio" };
        push(out, "claude", name, kind, url.or(s["command"].as_str()).unwrap_or(""));
    }
}

fn unquote(s: &str) -> String { s.trim().trim_matches(|c| c == '"' || c == '\'').to_string() }

/// Đọc tối giản các bảng `[mcp_servers.<tên>]` (bỏ qua bảng con như `.env`).
pub fn parse_codex(text: &str, out: &mut BTreeMap<String, External>) {
    let mut found: Vec<(String, String, String)> = Vec::new();
    let mut cur: Option<usize> = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            let head = line.trim_start_matches('[').trim_end_matches(']').trim();
            cur = head.strip_prefix("mcp_servers.").map(unquote).filter(|n| !n.contains('.')).map(|n| {
                found.push((n, "stdio".into(), String::new()));
                found.len() - 1
            });
            continue;
        }
        let (Some(i), Some((k, v))) = (cur, line.split_once('=')) else { continue };
        match k.trim() {
            "url" => { found[i].1 = "http".into(); found[i].2 = unquote(v); }
            "command" if found[i].1 == "stdio" => found[i].2 = unquote(v),
            _ => {}
        }
    }
    for (name, kind, raw) in found { push(out, "codex", &name, &kind, &raw); }
}

/// Bảng `NAME TYPE STATUS COMMAND/URL` của `agy mcp list`; bỏ phần Cascade đã đồng bộ.
pub fn parse_agy(text: &str, skip: &[String], out: &mut BTreeMap<String, External>) {
    for line in text.lines().skip_while(|l| !l.trim_start().starts_with("NAME")).skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        let [name, kind, _status, rest @ ..] = cols.as_slice() else { continue };
        if skip.iter().any(|s| s == name) { continue; }
        let kind = if kind.eq_ignore_ascii_case("stdio") { "stdio" } else { "http" };
        push(out, "agy", name, kind, rest.first().copied().unwrap_or(""));
    }
}

fn claude_files(cfg: &AppConfig) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".claude.json")).into_iter().collect();
    v.push(cfg.claude_home.join(".claude.json"));
    v.dedup();
    v
}

pub async fn scan(cfg: &AppConfig) -> Vec<External> {
    let mut out = BTreeMap::new();
    for p in claude_files(cfg) {
        if let Some(v) = std::fs::read_to_string(p).ok().and_then(|r| serde_json::from_str::<Value>(&r).ok()) {
            parse_claude(&v, &mut out);
        }
    }
    if let Ok(t) = std::fs::read_to_string(cfg.codex_home.join("config.toml")) { parse_codex(&t, &mut out); }
    let run = tokio::process::Command::new(&cfg.agy_bin).args(["mcp", "list"]).kill_on_drop(true).output();
    if let Ok(Ok(o)) = tokio::time::timeout(Duration::from_secs(15), run).await {
        parse_agy(&String::from_utf8_lossy(&o.stdout), &super::load(cfg).agy_synced, &mut out);
    }
    out.into_values().collect()
}
