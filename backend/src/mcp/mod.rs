//! Danh mục MCP dùng chung cho cả 3 CLI: bật/tắt, chọn CLI, khóa mã hóa bằng khóa chủ (tệp quyền 600).
//! Bật toàn cục cho mọi dự án; `cascade_context` và Stitch vẫn do context_bridge gắn như trước.

pub mod agy_sync;
pub mod attach;
pub mod presets;
pub mod probe;
pub mod routes;
pub mod stitch_key;

use crate::auth::totp::{decrypt_secret, encrypt_secret};
use crate::config::AppConfig;
use crate::error::AppError;
use presets::{Preset, PRESETS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const CLIS: [&str; 3] = ["agy", "claude", "codex"];

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Entry {
    pub enabled: bool,
    pub clis: Vec<String>,
    pub secret: Option<String>,
    pub hint: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Stored {
    pub servers: BTreeMap<String, Entry>,
    /// Tên server Cascade đã thêm vào cấu hình toàn cục của agy, để gỡ đúng phần của mình.
    pub agy_synced: Vec<String>,
}

fn path(cfg: &AppConfig) -> PathBuf { cfg.data_dir.join("mcp.json") }

pub fn load(cfg: &AppConfig) -> Stored {
    std::fs::read_to_string(path(cfg)).ok().and_then(|r| serde_json::from_str(&r).ok()).unwrap_or_default()
}

pub fn save(cfg: &AppConfig, s: &Stored) -> Result<(), AppError> {
    let raw = serde_json::to_string_pretty(s).map_err(|e| AppError::Internal(e.to_string()))?;
    let p = path(cfg);
    std::fs::write(&p, raw).map_err(|e| AppError::Internal(format!("mcp.json: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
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

/// Một server đã sẵn sàng gắn vào lượt chạy.
pub struct Active {
    pub preset: &'static Preset,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub secret: Option<String>,
}

pub fn resolve(cfg: &AppConfig, p: &'static Preset, e: &Entry) -> Active {
    Active {
        preset: p,
        args: p.args.iter().map(|a| fill(cfg, a)).collect(),
        env: p.env.iter().map(|(k, v)| (k.to_string(), fill(cfg, v))).collect(),
        secret: secret_of(cfg, e),
    }
}

/// Các server bật cho `cli`, đủ khóa bắt buộc và đủ tệp cần có.
pub fn active(cfg: &AppConfig, cli: &str) -> Vec<Active> {
    let s = load(cfg);
    PRESETS.iter().filter_map(|p| {
        let e = s.servers.get(p.id)?;
        let on = e.enabled && e.clis.iter().any(|c| c == cli) && available(cfg, p);
        let a = resolve(cfg, p, e);
        (on && (!p.secret_required || a.secret.is_some())).then_some(a)
    }).collect()
}

#[derive(Deserialize, Default)]
pub struct Update {
    pub enabled: Option<bool>,
    pub clis: Option<Vec<String>>,
    pub secret: Option<String>,
    #[serde(default)]
    pub clear_secret: bool,
}

pub fn update(cfg: &AppConfig, id: &str, u: Update) -> Result<(), AppError> {
    let p = presets::find(id).ok_or_else(|| AppError::NotFound(format!("Không có MCP {id}.")))?;
    let mut s = load(cfg);
    let mut e = entry_of(&s, id);
    if let Some(clis) = u.clis {
        if clis.iter().any(|c| !CLIS.contains(&c.as_str())) {
            return Err(AppError::BadRequest("CLI không hợp lệ.".into()));
        }
        e.clis = CLIS.iter().filter(|c| clis.iter().any(|x| x == *c)).map(|c| c.to_string()).collect();
    }
    if u.clear_secret {
        e.secret = None;
        e.hint = None;
    }
    if let Some(raw) = u.secret.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        if p.secret.is_none() || !(8..=500).contains(&raw.len()) || !raw.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(AppError::BadRequest("Khóa không đúng dạng.".into()));
        }
        e.secret = Some(hex::encode(encrypt_secret(&cfg.master_key, raw.as_bytes())?));
        e.hint = Some(format!("…{}", &raw[raw.len() - 4..]));
    }
    if let Some(on) = u.enabled {
        e.enabled = on;
    }
    if e.enabled && p.secret_required && e.secret.is_none() {
        return Err(AppError::BadRequest(format!("{} cần khóa trước khi bật.", p.name)));
    }
    if e.enabled && !available(cfg, p) {
        return Err(AppError::BadRequest(format!("{} chưa dùng được: {}.", p.name, p.needs)));
    }
    s.servers.insert(id.to_string(), e);
    save(cfg, &s)
}
