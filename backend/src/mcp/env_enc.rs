//! Mã hóa giá trị env của MCP tùy chỉnh trong `mcp.json`: `enc:v1:` + hex của `encrypt_secret`.
//! Chuỗi rỗng giữ nguyên rỗng.

use super::{load_strict, modify, Stored};
use crate::auth::totp::{decrypt_secret, encrypt_secret};
use crate::config::AppConfig;
use crate::error::AppError;
use std::collections::BTreeMap;

pub const PREFIX: &str = "enc:v1:";

/// Luôn mã hóa giá trị không rỗng, kể cả khi nó trông như đã mã hóa.
pub fn seal(cfg: &AppConfig, plain: &str) -> Result<String, AppError> {
    if plain.is_empty() { return Ok(String::new()); }
    Ok(format!("{PREFIX}{}", hex::encode(encrypt_secret(&cfg.master_key, plain.as_bytes())?)))
}

/// `None` khi không giải mã được. Giá trị không có tiền tố là env rõ chưa chuyển, trả nguyên.
pub fn open(cfg: &AppConfig, stored: &str) -> Option<String> {
    let Some(body) = stored.strip_prefix(PREFIX) else { return Some(stored.to_string()) };
    let blob = hex::decode(body).ok()?;
    String::from_utf8(decrypt_secret(&cfg.master_key, &blob).ok()?).ok()
}

/// Một giá trị lỗi là cả server lỗi.
pub fn open_all(cfg: &AppConfig, env: &BTreeMap<String, String>) -> Option<Vec<(String, String)>> {
    env.iter().map(|(k, v)| Some((k.clone(), open(cfg, v)?))).collect()
}

/// Cảnh báo cho các MCP tùy chỉnh đang bật mà env không giải mã được.
pub fn warnings(cfg: &AppConfig, s: &Stored) -> Vec<String> {
    s.custom.iter().filter(|c| c.entry.enabled && open_all(cfg, &c.def.env).is_none())
        .map(|c| format!("Bỏ qua MCP {}: không giải mã được env. Hãy nhập lại giá trị env.", c.def.name))
        .collect()
}

fn is_plain(v: &str) -> bool { !v.is_empty() && !v.starts_with(PREFIX) }

/// Chạy lúc khởi động: mã hóa env rõ còn trong `mcp.json`. Không có gì cần đổi thì không ghi đĩa.
pub fn migrate_plaintext_envs(cfg: &AppConfig) -> Result<(), AppError> {
    if !load_strict(cfg)?.custom.iter().any(|c| c.def.env.values().any(|v| is_plain(v))) { return Ok(()); }
    modify(cfg, |s| {
        for v in s.custom.iter_mut().flat_map(|c| c.def.env.values_mut()).filter(|v| is_plain(v)) {
            *v = seal(cfg, v)?;
        }
        Ok(())
    })
}
