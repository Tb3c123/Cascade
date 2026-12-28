//! Danh mục MCP dùng chung cho cả 3 CLI: bật/tắt, chọn CLI, khóa mã hóa bằng khóa chủ (tệp quyền 600).
//! Bật toàn cục cho mọi dự án; `cascade_context` và Stitch vẫn do context_bridge gắn như trước.

pub mod agy_sync;
pub mod attach;
pub mod custom;
pub mod external;
pub mod presets;
pub mod probe;
pub mod routes;
pub mod stitch_key;
pub mod store;

use crate::auth::totp::decrypt_secret;
use crate::config::AppConfig;
use crate::error::AppError;
pub use custom::{apply, Update};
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

/// Một server đã sẵn sàng gắn vào lượt chạy (preset hoặc tùy chỉnh). `command` trống nghĩa là http.
pub struct Active {
    pub id: String,
    pub name: String,
    pub command: String,
    pub url: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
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
        env: p.env.iter().map(|(k, v)| (k.to_string(), fill(cfg, v))).collect(),
        key, secret: secret_of(cfg, e),
    }
}

/// Các server bật cho `cli`: preset đủ khóa bắt buộc và đủ tệp cần có, cộng MCP tùy chỉnh đang bật.
pub fn active(cfg: &AppConfig, cli: &str) -> Vec<Active> {
    let s = load(cfg);
    let on = |e: &Entry| e.enabled && e.clis.iter().any(|c| c == cli);
    let mut out: Vec<Active> = PRESETS.iter().filter_map(|p| {
        let e = s.servers.get(p.id)?;
        let a = resolve(cfg, p, e);
        (on(e) && available(cfg, p) && (!p.secret_required || a.secret.is_some())).then_some(a)
    }).collect();
    out.extend(s.custom.iter().filter(|c| on(&c.entry)).map(|c| c.resolve(cfg)));
    out
}

/// Bật/tắt, đổi CLI, đổi khóa cho preset hoặc MCP tùy chỉnh.
pub fn update(cfg: &AppConfig, id: &str, u: Update) -> Result<(), AppError> {
    modify(cfg, |s| {
        if let Some(c) = s.custom.iter_mut().find(|c| c.id() == id) {
            let takes = c.key().is_some();
            return apply(cfg, &mut c.entry, u, takes);
        }
        let p = presets::find(id).ok_or_else(|| AppError::NotFound(format!("Không có MCP {id}.")))?;
        let mut e = entry_of(s, id);
        apply(cfg, &mut e, u, p.secret.is_some())?;
        if e.enabled && p.secret_required && e.secret.is_none() {
            return Err(AppError::BadRequest(format!("{} cần khóa trước khi bật.", p.name)));
        }
        if e.enabled && !available(cfg, p) {
            return Err(AppError::BadRequest(format!("{} chưa dùng được: {}.", p.name, p.needs)));
        }
        s.servers.insert(id.to_string(), e);
        Ok(())
    })
}

/// Lượt từ máy khác không được gắn MCP, nhưng agy chỉ có cấu hình MCP toàn cục và không có cờ tắt theo lượt.
pub fn warn_remote_agy(cli: &str) {
    if cli == "agy" {
        tracing::warn!("Lượt remote chạy agy: MCP trong cấu hình toàn cục của agy vẫn có thể được nạp.");
    }
}
