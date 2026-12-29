//! Danh mục MCP dùng chung cho cả 3 CLI: bật/tắt, chọn CLI, khóa mã hóa bằng khóa chủ (tệp quyền 600).
//! Bật toàn cục cho mọi dự án; `cascade_context` và Stitch vẫn do context_bridge gắn như trước.

pub mod agy_guard;
pub mod agy_sync;
pub mod attach;
mod attach_headers;
pub mod compat;
pub mod custom;
mod custom_check;
pub mod env_enc;
pub mod external;
pub mod import;
mod import_parse;
pub mod presets;
pub mod probe;
pub mod probe_cache;
mod probe_run;
pub mod project;
mod project_routes;
pub mod routes;
pub mod stitch_key;
pub mod store;
pub mod token_scan;
pub mod toggle;
mod view;

use crate::auth::totp::decrypt_secret;
use crate::config::AppConfig;
pub use toggle::{apply, update, Update};
pub use store::{load, load_strict, modify};
use presets::{Preset, PRESETS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const CLIS: [&str; 3] = ["agy", "claude", "codex"];

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Entry {
    pub enabled: bool,
    pub clis: Vec<String>,
    pub secret: Option<String>,
    pub hint: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Stored {
    pub servers: BTreeMap<String, Entry>,
    /// Tên server Cascade đã thêm vào cấu hình toàn cục của agy, để gỡ đúng phần của mình.
    pub agy_synced: Vec<String>,
    /// MCP người dùng tự thêm (xem `custom`).
    pub custom: Vec<custom::Custom>,
    /// Ghi đè bật/tắt theo dự án: `workspace_id` (chữ thường) → `mcp_id` → bật (xem `project`).
    pub projects: BTreeMap<String, BTreeMap<String, bool>>,
}

pub fn fill(cfg: &AppConfig, s: &str) -> String {
    s.replace("{data_dir}", &cfg.data_dir.to_string_lossy()).replace("{shared_dir}", &cfg.shared_dir.to_string_lossy())
}

pub fn available(cfg: &AppConfig, p: &Preset) -> bool {
    p.requires_file.is_none_or(|f| Path::new(&fill(cfg, f)).is_file())
}

pub fn entry_of(s: &Stored, id: &str) -> Entry {
    s.servers.get(id).cloned().unwrap_or_else(|| Entry { clis: CLIS.map(String::from).to_vec(), ..Default::default() })
}

pub fn secret_of(cfg: &AppConfig, e: &Entry) -> Option<String> {
    let blob = hex::decode(e.secret.as_ref()?).ok()?;
    String::from_utf8(decrypt_secret(&cfg.master_key, &blob).ok()?).ok()
}

/// Cách đưa khóa vào server: biến môi trường (stdio) hoặc header (http).
pub enum Key {
    Env(String),
    Header { name: String, prefix: String },
}

/// Header của MCP plugin; `private` = chứa giá trị người dùng nhập.
#[derive(Default)]
pub struct Header { pub name: String, pub value: String, pub private: bool }

/// Một server đã sẵn sàng gắn vào lượt chạy (preset, tùy chỉnh hoặc plugin). `command` trống nghĩa là http.
pub struct Active {
    pub id: String,
    pub name: String,
    pub command: String,
    pub url: String,
    pub args: Vec<String>,
    /// Env tĩnh từ định nghĩa plugin: codex nhận qua `-c ...env={}`, không đặt lên tiến trình codex.
    pub static_env: Vec<(String, String)>,
    /// Env người dùng nhập (và env preset).
    pub env: Vec<(String, String)>,
    pub headers: Vec<Header>,
    pub key: Option<Key>,
    pub secret: Option<String>,
}

impl Active {
    pub fn is_http(&self) -> bool { self.command.is_empty() }
}

pub fn resolve(cfg: &AppConfig, p: &Preset, e: &Entry) -> Active {
    let key = p.secret.as_ref().map(|k| match k {
        presets::Secret::Env(n) => Key::Env(n.to_string()),
        presets::Secret::Header { name, prefix } => Key::Header { name: name.to_string(), prefix: prefix.to_string() },
    });
    Active {
        id: p.id.into(), name: p.name.into(), command: p.command.into(), url: p.url.into(),
        args: p.args.iter().map(|a| fill(cfg, a)).collect(),
        static_env: vec![],
        headers: vec![],
        env: p.env.iter().map(|(k, v)| (k.to_string(), fill(cfg, v))).collect(),
        key, secret: secret_of(cfg, e),
    }
}

/// Các server bật toàn cục cho `cli`.
pub fn active(cfg: &AppConfig, cli: &str) -> Vec<Active> { active_for_workspace(cfg, cli, None) }

/// Preset đủ khóa bắt buộc và đủ tệp cần có, cộng MCP tùy chỉnh đang bật và MCP plugin đã duyệt.
/// `ws`: ghi đè của dự án chỉ thay cờ `enabled`, mọi điều kiện còn lại vẫn giữ.
pub fn active_for_workspace(cfg: &AppConfig, cli: &str, ws: Option<&str>) -> Vec<Active> {
    let s = load(cfg);
    let over = project::overrides(&s, cli, ws);
    let on = |id: &str, e: &Entry| over.get(id).copied().unwrap_or(e.enabled) && e.clis.iter().any(|c| c == cli);
    let mut out: Vec<Active> = PRESETS.iter().filter_map(|p| {
        let e = entry_of(&s, p.id);
        if !on(p.id, &e) { return None; }
        let a = resolve(cfg, p, &e);
        (available(cfg, p) && (!p.secret_required || a.secret.is_some())).then_some(a)
    }).collect();
    out.extend(s.custom.iter().filter(|c| on(c.id(), &c.entry)).filter_map(|c| c.resolve(cfg).map_err(|e| tracing::warn!("{e}")).ok()));
    out.extend(crate::plugins::mcp::active_with(cfg, cli, &over));
    out
}
