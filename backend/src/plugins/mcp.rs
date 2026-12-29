//! MCP của plugin: trạng thái duyệt theo hash, danh sách cho giao diện và phần gắn cho claude/codex.

use super::mcp_def::{self, Def};
use super::{mcp_build, store, McpPreview};
use crate::config::AppConfig;
use crate::mcp::{env_enc, Active};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// 0.39.0 chưa hỗ trợ agy.
pub const CLIS: [&str; 2] = ["claude", "codex"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct McpState {
    pub enabled: bool,
    pub clis: Vec<String>,
    pub approved_hash: Option<String>,
    /// Giá trị `${VAR}` người dùng nhập, mã hóa `enc:v1:`.
    pub inputs: BTreeMap<String, String>,
    pub needs_reapprove: bool,
}

impl McpState {
    pub fn approved(&self, d: &Def) -> bool { d.hash.is_some() && self.approved_hash == d.hash }
    fn stale(&self, d: &Def) -> bool { self.needs_reapprove || (self.approved_hash.is_some() && !self.approved(d)) }
    fn live(&self, p: &store::Plugin, d: &Def) -> bool { self.live_as(p, d, self.enabled) }
    /// `on`: cờ bật sau ghi đè theo dự án; không vượt qua được cổng duyệt.
    fn live_as(&self, p: &store::Plugin, d: &Def, on: bool) -> bool { p.enabled && on && !self.needs_reapprove && self.approved(d) }
    /// Giá trị rõ; mục không giải mã được coi như chưa nhập.
    pub fn open(&self, cfg: &AppConfig) -> BTreeMap<String, String> {
        self.inputs.iter().filter_map(|(k, v)| Some((k.clone(), env_enc::open(cfg, v)?))).collect()
    }
}

/// `plg-<server>-<băm plugin+server>`: hợp lệ cho claude lẫn khóa TOML của codex, không trùng giữa các plugin.
pub fn mcp_id(plugin_id: &str, server: &str) -> String {
    let name: String = server.chars().take(32)
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c.to_ascii_lowercase() } else { '-' }).collect();
    let tail = hex::encode(Sha256::digest(format!("{plugin_id}\0{server}")));
    format!("plg-{name}-{}", &tail[..6])
}

fn each<'a>(cfg: &'a AppConfig, id: &'a str, p: &'a store::Plugin) -> impl Iterator<Item = (&'a McpPreview, Def, McpState)> {
    p.manifest.mcp.iter().map(move |m| (m, mcp_def::load(cfg, id, &p.sha, m), p.mcp_states.get(&m.name).cloned().unwrap_or_default()))
}

/// `mcp_states` của một plugin; không bao giờ kèm giá trị đã nhập.
pub fn states(cfg: &AppConfig, id: &str, p: &store::Plugin) -> Vec<Value> {
    each(cfg, id, p).map(|(m, d, s)| json!({
        "id": mcp_id(id, &m.name), "name": m.name, "enabled": s.enabled, "clis": s.clis,
        "approved_hash": s.approved_hash, "current_hash": d.hash, "needs_reapprove": s.stale(&d),
        "set_inputs": s.open(cfg).into_keys().collect::<Vec<_>>(), "required_inputs": d.required,
        "unpinned_npx": d.unpinned_npx, "supported": d.reason.is_none(), "reason": d.reason,
    })).collect()
}

/// Dòng chỉ đọc cho tab MCP.
pub fn rows(cfg: &AppConfig) -> Vec<Value> {
    let mut out = Vec::new();
    for (id, p) in store::load(cfg).plugins {
        out.extend(each(cfg, &id, &p).map(|(m, d, s)| json!({
            "id": mcp_id(&id, &m.name), "name": m.name, "plugin_id": id, "plugin_name": p.manifest.name, "kind": m.kind,
            "enabled": s.live(&p, &d), "clis": s.clis, "needs_reapprove": s.stale(&d),
        })));
    }
    out
}

/// So hash mỗi lần dựng. Lượt remote không tới đây (`prepare_mcp_and_env` dừng sớm).
pub fn active_with(cfg: &AppConfig, cli: &str, over: &BTreeMap<String, bool>) -> Vec<Active> {
    if !CLIS.contains(&cli) { return vec![]; }
    let mut out = Vec::new();
    for (id, p) in store::load(cfg).plugins.iter().filter(|(_, p)| p.enabled) {
        for (m, d, s) in each(cfg, id, p) {
            let mid = mcp_id(id, &m.name);
            if !s.live_as(p, &d, over.get(&mid).copied().unwrap_or(s.enabled)) || !s.clis.iter().any(|c| c == cli) { continue; }
            match mcp_build::build(&d, &mid, &m.name, &s.open(cfg)) {
                Ok(a) => out.push(a),
                Err(e) => tracing::warn!("Bỏ qua MCP {} của plugin {id}: {e}", m.name),
            }
        }
    }
    out
}

/// Sau khi cập nhật: MCP có hash khác bản đã duyệt thì tắt và chờ duyệt lại; MCP không còn thì bỏ.
pub fn revalidate(cfg: &AppConfig, id: &str, p: &mut store::Plugin) {
    let hashes: BTreeMap<String, Option<String>> = each(cfg, id, p).map(|(m, d, _)| (m.name.clone(), d.hash)).collect();
    p.mcp_states.retain(|name, s| {
        let Some(hash) = hashes.get(name) else { return false };
        if s.approved_hash.is_some() && s.approved_hash != *hash { (s.enabled, s.needs_reapprove) = (false, true); }
        true
    });
}
