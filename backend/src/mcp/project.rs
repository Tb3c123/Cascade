//! Bật/tắt MCP riêng theo dự án: `mcp.json` mục `projects` (không nằm trong repo). Không có khóa thì
//! kế thừa toàn cục. Chỉ thay cờ `enabled` cho claude/codex; agy luôn dùng cấu hình toàn cục.

use super::{active_for_workspace, attach, load, modify, presets::PRESETS, stitch_key, Stored, CLIS};
use crate::config::AppConfig;
use crate::error::AppError;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const AGY_NOTE: &str = "agy dùng cấu hình MCP toàn cục: Bật riêng/Tắt riêng theo dự án chỉ áp dụng cho claude và codex.";
/// Server do Cascade gắn trực tiếp, không tắt được theo dự án.
const LOCKED: [&str; 3] = ["cascade_context", "mcp-stitch", stitch_key::ID];

fn key(ws: &str) -> String { ws.to_ascii_lowercase() }

/// Phần ghi đè áp dụng cho một lượt chạy.
pub fn overrides(s: &Stored, cli: &str, ws: Option<&str>) -> BTreeMap<String, bool> {
    ws.filter(|_| cli != "agy").and_then(|w| s.projects.get(&key(w))).cloned().unwrap_or_default()
}

fn item(id: &str, name: &str, source: &str, on: bool, clis: &[String]) -> Value {
    json!({ "id": id, "name": name, "source": source, "global_enabled": on, "clis": clis, "locked": false })
}

fn catalog(cfg: &AppConfig, s: &Stored) -> Vec<Value> {
    let all = CLIS.map(String::from).to_vec();
    let mut out: Vec<Value> = PRESETS.iter().map(|p| {
        let e = super::entry_of(s, p.id);
        item(p.id, p.name, "preset", e.enabled, &e.clis)
    }).collect();
    out.extend(s.custom.iter().map(|c| item(c.id(), &c.def.name, "custom", c.entry.enabled, &c.entry.clis)));
    out.extend(crate::plugins::mcp::rows(cfg).iter().map(|r| json!({ "id": r["id"], "name": r["name"],
        "source": "plugin", "global_enabled": r["enabled"], "clis": r["clis"], "locked": false })));
    let stitch = !crate::api::integrations::stitch::load_stitch_key(cfg).is_empty();
    for (id, name, on) in [("cascade_context", "Cascade context", true), ("mcp-stitch", "Stitch", stitch)] {
        let mut v = item(id, name, "system", on, &all);
        v["locked"] = true.into();
        out.push(v);
    }
    out
}

/// Danh mục của một dự án kèm trạng thái thực tế (đã tính điều kiện khóa, CLI, duyệt, trùng biến codex).
pub fn items(cfg: &AppConfig, ws: &str) -> Vec<Value> {
    let s = load(cfg);
    let over = s.projects.get(&key(ws)).cloned().unwrap_or_default();
    let claude: BTreeSet<String> = active_for_workspace(cfg, "claude", Some(ws)).into_iter().map(|a| a.id).collect();
    let codex: BTreeSet<String> = attach::codex_usable_for(cfg, Some(ws)).0.into_iter().map(|a| a.id).collect();
    catalog(cfg, &s).into_iter().map(|mut v| {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        let locked = v["locked"] == true;
        let system_on = v["global_enabled"] == true;
        v["override"] = json!(over.get(&id).filter(|_| !locked));
        v["effective_claude"] = if locked { system_on } else { claude.contains(&id) }.into();
        v["effective_codex"] = if locked { system_on } else { codex.contains(&id) }.into();
        v
    }).collect()
}

/// `mode`: `None` là kế thừa toàn cục.
pub fn set(cfg: &AppConfig, ws: &str, id: &str, mode: Option<bool>) -> Result<(), AppError> {
    if LOCKED.contains(&id) {
        return Err(AppError::BadRequest("MCP hệ thống không tắt/bật riêng theo dự án được.".into()));
    }
    if mode.is_some() && !catalog(cfg, &load(cfg)).iter().any(|v| v["id"] == id) {
        return Err(AppError::NotFound(format!("Không có MCP {id}.")));
    }
    modify(cfg, |s| {
        let map = s.projects.entry(key(ws)).or_default();
        match mode {
            Some(on) => { map.insert(id.to_string(), on); }
            None => { map.remove(id); }
        }
        s.projects.retain(|_, m| !m.is_empty());
        Ok(())
    })
}

/// Bỏ mọi ghi đè của một server (dùng khi đã giữ khóa `mcp.json`).
pub fn drop_server(s: &mut Stored, id: &str) {
    s.projects.values_mut().for_each(|m| { m.remove(id); });
    s.projects.retain(|_, m| !m.is_empty());
}

fn cleanup(cfg: &AppConfig, f: impl FnOnce(&mut Stored)) {
    if load(cfg).projects.is_empty() { return; }
    if let Err(e) = modify(cfg, |s| { f(s); Ok(()) }) {
        tracing::warn!("Không dọn được ghi đè MCP theo dự án: {e}");
    }
}

pub fn forget_workspace(cfg: &AppConfig, ws: &str) {
    cleanup(cfg, |s| { s.projects.remove(&key(ws)); });
}

pub fn forget_server(cfg: &AppConfig, id: &str) {
    cleanup(cfg, |s| drop_server(s, id));
}
