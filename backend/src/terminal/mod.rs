//! Terminal web để đăng nhập claude và agy: tắt sẵn, bật và mỗi lần mở đều cần mã TOTP.
//! Nhật ký chỉ ghi lúc mở, đóng, đổi cài đặt; không bao giờ ghi nội dung gõ hay hiện ra.

#[cfg(unix)]
pub mod pty;
#[cfg(unix)]
pub mod relay;
#[cfg(windows)]
#[path = "win_relay.rs"]
pub mod relay;
pub mod routes;
pub mod session;
pub mod ticket;

use crate::auth::session::{check_attempt_lock, record_failed_attempt};
use crate::auth::totp::{decrypt_secret, verify_totp_code};
use crate::auth::unix_now;
use crate::config::AppConfig;
use crate::db::{attempt_repo, auth_repo};
use crate::error::AppError;
use crate::state::AppState;
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Menu cố định chỉ gồm các lệnh đăng nhập chính chủ.
    Login,
    /// Shell đầy đủ trong container, phải bật riêng.
    Shell,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self { Mode::Login => "login", Mode::Shell => "shell" }
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug)]
pub struct Settings {
    pub enabled: bool,
    pub full_shell: bool,
}

/// `CASCADE_TERMINAL=off` khóa hẳn terminal web, giao diện không bật được.
pub fn locked_by_env() -> bool {
    std::env::var("CASCADE_TERMINAL").is_ok_and(|v| v.eq_ignore_ascii_case("off"))
}

fn settings_path(cfg: &AppConfig) -> PathBuf { cfg.data_dir.join("terminal.json") }
fn audit_path(cfg: &AppConfig) -> PathBuf { cfg.data_dir.join("terminal-audit.log") }

pub fn load(cfg: &AppConfig) -> Settings {
    if locked_by_env() {
        return Settings::default();
    }
    std::fs::read_to_string(settings_path(cfg))
        .ok()
        .and_then(|raw| serde_json::from_str::<Settings>(&raw).ok())
        .map(|s| Settings { enabled: s.enabled, full_shell: s.enabled && s.full_shell })
        .unwrap_or_default()
}

pub fn save(cfg: &AppConfig, s: Settings) -> Result<(), AppError> {
    let raw = serde_json::to_string(&s).map_err(|e| AppError::Internal(e.to_string()))?;
    std::fs::write(settings_path(cfg), raw).map_err(|e| AppError::Internal(format!("terminal.json: {e}")))
}

/// Ghi một dòng JSON: thời điểm, sự kiện, chế độ, IP, lý do.
pub fn audit(cfg: &AppConfig, event: &str, mode: &str, ip: &str, reason: &str) {
    let line = serde_json::json!({ "at": unix_now(), "event": event, "mode": mode, "ip": ip, "reason": reason });
    let file = std::fs::OpenOptions::new().create(true).append(true).open(audit_path(cfg));
    if let Ok(mut f) = file {
        let _ = writeln!(f, "{line}");
    }
}

pub fn recent_audit(cfg: &AppConfig, n: usize) -> Vec<serde_json::Value> {
    let raw = std::fs::read_to_string(audit_path(cfg)).unwrap_or_default();
    raw.lines().rev().take(n).filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// IP người dùng: ưu tiên header của Cloudflare, rồi X-Forwarded-For.
pub fn client_ip(headers: &HeaderMap) -> String {
    let pick = |name: &str| headers.get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
    pick("cf-connecting-ip")
        .or_else(|| pick("x-forwarded-for").map(|v| v.split(',').next().unwrap_or("").trim().to_string()))
        .or_else(|| pick("x-real-ip"))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "?".into())
}

/// Kiểm mã TOTP dùng chung khóa thử sai; mỗi mã chỉ dùng một lần.
pub async fn check_totp(st: &AppState, code: String) -> Result<(), AppError> {
    let key = st.config.master_key;
    let now = unix_now().max(0) as u64;
    st.db.run(move |conn| {
        check_attempt_lock(conn, "terminal")?;
        let cfg = auth_repo::get_auth_config(conn)?
            .ok_or_else(|| AppError::Unauthorized("Chưa có cấu hình TOTP.".into()))?;
        let secret = decrypt_secret(&key, &cfg.totp_secret_enc)?;
        let Some(step) = verify_totp_code(&secret, &code, now, cfg.last_totp_step)? else {
            if let Some(retry_after) = record_failed_attempt(conn, "terminal")? {
                return Err(AppError::TooManyRequests {
                    retry_after,
                    message: format!("Sai mã TOTP quá 5 lần. Khóa {retry_after}s."),
                });
            }
            return Err(AppError::Unauthorized("Mã TOTP không hợp lệ hoặc đã dùng, chờ mã mới.".into()));
        };
        attempt_repo::clear_attempt(conn, "terminal")?;
        auth_repo::update_totp_step(conn, step, false)
    }).await
}
