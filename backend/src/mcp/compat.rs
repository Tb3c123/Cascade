//! Huy hiệu tương thích tĩnh của từng MCP, tính động mỗi lần xem danh mục.

use super::{custom::Custom, env_enc, presets, secret_of, token_scan, Entry, Stored};
use crate::config::AppConfig;
use serde_json::{json, Value};

fn warn(cli: &str, code: &str, message: String) -> Value { json!({ "cli": cli, "code": code, "message": message }) }

/// Một server đặt biến khóa hoặc env lên tiến trình codex.
struct Vars<'a> { id: &'a str, name: &'a str, entry: &'a Entry, secret_env: Option<&'a str>, env: Vec<&'a str> }

fn codex_servers(s: &Stored) -> Vec<Vars<'_>> {
    let custom = s.custom.iter().filter(|c| !c.is_http()).map(|c: &Custom| Vars {
        id: c.id(), name: &c.def.name, entry: &c.entry, secret_env: c.def.secret_env.as_deref(), env: c.def.env.keys().map(String::as_str).collect(),
    });
    // Preset chỉ đặt biến khóa khi đã lưu khóa.
    let preset = presets::PRESETS.iter().filter_map(|p| {
        let entry = s.servers.get(p.id).filter(|e| e.secret.is_some())?;
        let Some(presets::Secret::Env(name)) = p.secret.as_ref() else { return None };
        Some(Vars { id: p.id, name: p.name, entry, secret_env: Some(*name), env: vec![] })
    });
    custom.chain(preset).filter(|v| v.entry.clis.iter().any(|c| c == "codex")).collect()
}

fn codex_clash(cfg: &AppConfig, s: &Stored, id: &str) -> Option<Value> {
    let all = codex_servers(s);
    let me = all.iter().find(|v| v.id == id)?;
    let var = me.secret_env?;
    let mine = secret_of(cfg, me.entry);
    let other = all.iter().find(|o| {
        let same_value = o.secret_env == Some(var) && mine.is_some() && secret_of(cfg, o.entry) == mine;
        o.id != id && !same_value && (o.secret_env == Some(var) || o.env.contains(&var))
    })?;
    let when = if me.entry.enabled && other.entry.enabled { "đang trùng" } else { "nếu bật sẽ trùng" };
    Some(warn("codex", "codex_secret_env", format!("Biến {var} {when} với MCP {}; codex chỉ gắn được một.", other.name)))
}

pub fn of(cfg: &AppConfig, s: &Stored, id: &str) -> Value {
    let mut warnings = Vec::new();
    if let Some(c) = s.custom.iter().find(|c| c.id() == id) {
        let found = token_scan::scan(&c.def.args, &c.def.url);
        if !found.is_empty() {
            let at: Vec<&str> = found.iter().map(|w| w.location.as_str()).collect();
            warnings.push(warn("all", "plain_token", format!("Có vẻ còn token để trần ở {}.", at.join(", "))));
        }
        if env_enc::open_all(cfg, &c.def.env).is_none() {
            warnings.push(warn("all", "env_decrypt", "Không giải mã được env. Hãy nhập lại giá trị env.".into()));
        }
    }
    warnings.extend(codex_clash(cfg, s, id));
    json!({ "ok": warnings.is_empty(), "warnings": warnings })
}
