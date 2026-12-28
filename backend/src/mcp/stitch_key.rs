//! Khóa Stitch nằm trong danh mục MCP (mục `stitch`, mã hóa bằng khóa chủ) thay cho `stitch_config.json` chữ thường.
//! Bản cũ còn khóa trong `stitch_config.json` thì lần đọc đầu tự chuyển sang rồi xóa khóa khỏi tệp cũ.
//! Biến môi trường `STITCH_API_KEY` vẫn được ưu tiên như trước.

use super::{entry_of, load, modify, secret_of, Entry};
use crate::auth::totp::encrypt_secret;
use crate::config::AppConfig;
use crate::error::AppError;
use serde_json::Value;

pub const ID: &str = "stitch";

fn legacy_path(cfg: &AppConfig) -> std::path::PathBuf { cfg.data_dir.join("stitch_config.json") }

fn legacy_key(cfg: &AppConfig) -> Option<String> {
    let raw = std::fs::read_to_string(legacy_path(cfg)).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    v.get("api_key").and_then(Value::as_str).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn save_key(cfg: &AppConfig, key: &str) -> Result<(), AppError> {
    let k = key.trim();
    let secret = (!k.is_empty()).then(|| encrypt_secret(&cfg.master_key, k.as_bytes())).transpose()?;
    modify(cfg, |s| {
        let mut e: Entry = entry_of(s, ID);
        e.secret = secret.map(hex::encode);
        e.hint = e.secret.is_some().then(|| format!("…{}", k.chars().rev().take(4).collect::<String>().chars().rev().collect::<String>()));
        e.enabled = e.secret.is_some();
        s.servers.insert(ID.to_string(), e);
        Ok(())
    })?;
    if legacy_path(cfg).is_file() {
        std::fs::write(legacy_path(cfg), "{}").map_err(|e| AppError::Internal(format!("stitch_config.json: {e}")))?;
    }
    Ok(())
}

pub fn load_key(cfg: &AppConfig) -> String {
    if let Ok(v) = std::env::var("STITCH_API_KEY") {
        if !v.trim().is_empty() { return v.trim().to_string(); }
    }
    if let Some(k) = secret_of(cfg, &entry_of(&load(cfg), ID)) {
        return k;
    }
    match legacy_key(cfg) {
        Some(k) => { let _ = save_key(cfg, &k); k }
        None => String::new(),
    }
}

pub fn hint(cfg: &AppConfig) -> Option<String> {
    entry_of(&load(cfg), ID).hint
}
