//! Chặn bật cho agy một MCP trùng tên với MCP người dùng tự cài trong agy (đồng bộ sẽ ghi đè mất).

use super::{entry_of, external, load, Update};
use crate::config::AppConfig;
use crate::error::AppError;

/// Gọi trước khi áp `u` cho MCP `id`. `force = true` là người dùng đã xác nhận.
pub async fn check(cfg: &AppConfig, id: &str, u: &Update) -> Result<(), AppError> {
    if u.force.unwrap_or(false) { return Ok(()); }
    let s = load(cfg);
    if s.agy_synced.iter().any(|x| x == id) { return Ok(()); }
    let entry = s.custom.iter().find(|c| c.id() == id).map_or_else(|| entry_of(&s, id), |c| c.entry.clone());
    let enabled = u.enabled.unwrap_or(entry.enabled);
    if !enabled || !u.clis.as_ref().unwrap_or(&entry.clis).iter().any(|c| c == "agy") { return Ok(()); }
    if external::scan(cfg).await.iter().any(|x| x.name == id && x.clis.iter().any(|c| c == "agy")) {
        return Err(AppError::Conflict(format!(
            "external_agy_conflict: agy đã có MCP {id} cài ngoài Cascade. Bật tiếp sẽ ghi đè cấu hình đó."
        )));
    }
    Ok(())
}
