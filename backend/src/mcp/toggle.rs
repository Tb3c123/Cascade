//! Bật/tắt, chọn CLI, đổi khóa: dùng chung cho preset lẫn MCP tùy chỉnh.

use super::{available, entry_of, modify, presets, Entry, CLIS};
use crate::auth::totp::encrypt_secret;
use crate::config::AppConfig;
use crate::error::AppError;
use serde::Deserialize;

#[derive(Deserialize, Default)]
pub struct Update {
    pub enabled: Option<bool>, pub clis: Option<Vec<String>>, pub secret: Option<String>,
    #[serde(default)]
    pub clear_secret: bool,
    /// Đã xác nhận bật đè MCP ngoài cùng tên trên agy (xem `agy_guard`).
    pub force: Option<bool>,
}

/// Áp bật/tắt, CLI, khóa vào một mục; `takes_key` = server này có chỗ nhận khóa.
pub fn apply(cfg: &AppConfig, e: &mut Entry, u: Update, takes_key: bool) -> Result<(), AppError> {
    if let Some(clis) = u.clis {
        if clis.iter().any(|c| !CLIS.contains(&c.as_str())) {
            return Err(AppError::BadRequest("CLI không hợp lệ.".into()));
        }
        e.clis = CLIS.iter().filter(|c| clis.iter().any(|x| x == *c)).map(|c| c.to_string()).collect();
    }
    if u.clear_secret { (e.secret, e.hint) = (None, None); }
    if let Some(raw) = u.secret.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        if !takes_key || !(8..=500).contains(&raw.len()) || !raw.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(AppError::BadRequest("Khóa không đúng dạng.".into()));
        }
        e.secret = Some(hex::encode(encrypt_secret(&cfg.master_key, raw.as_bytes())?));
        e.hint = Some(format!("…{}", &raw[raw.len() - 4..]));
    }
    if let Some(on) = u.enabled { e.enabled = on; }
    Ok(())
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
