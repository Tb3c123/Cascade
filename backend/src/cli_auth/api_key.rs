//! API key: claude dùng biến `ANTHROPIC_API_KEY` (Cascade giữ key, mã hóa bằng khóa chủ, tệp quyền 600);
//! codex nhận key một lần qua stdin của `codex login --with-api-key` rồi tự giữ, Cascade không lưu.
//! agy không có đăng nhập bằng API key.

use super::codex_login::{codex_busy, running, view};
use super::{check, invalidate, parse};
use crate::auth::totp::{decrypt_secret, encrypt_secret};
use crate::config::AppConfig;
use crate::error::AppError;
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

#[derive(Serialize, Deserialize, Default)]
struct Stored {
    claude: Option<String>,
    claude_hint: Option<String>,
}

fn path(cfg: &AppConfig) -> PathBuf { cfg.data_dir.join("cli-keys.json") }

fn load(cfg: &AppConfig) -> Stored {
    std::fs::read_to_string(path(cfg)).ok().and_then(|r| serde_json::from_str(&r).ok()).unwrap_or_default()
}

fn save(cfg: &AppConfig, s: &Stored) -> Result<(), AppError> {
    let raw = serde_json::to_string(s).map_err(|e| AppError::Internal(e.to_string()))?;
    let p = path(cfg);
    std::fs::write(&p, raw).map_err(|e| AppError::Internal(format!("cli-keys.json: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn claude_key(cfg: &AppConfig) -> Option<String> {
    let blob = hex::decode(load(cfg).claude?).ok()?;
    String::from_utf8(decrypt_secret(&cfg.master_key, &blob).ok()?).ok()
}

/// Gắn API key vào lệnh của CLI tương ứng (hiện chỉ claude).
pub fn apply_env(cfg: &AppConfig, cli: &str, cmd: &mut Command) {
    if cli == "claude" {
        if let Some(key) = claude_key(cfg) {
            cmd.env("ANTHROPIC_API_KEY", key);
        }
    }
}

/// Chỉ cho biết đã có key và 4 ký tự cuối; không bao giờ trả key.
pub fn view_keys(cfg: &AppConfig) -> serde_json::Value {
    let s = load(cfg);
    serde_json::json!({ "claude": { "set": s.claude.is_some(), "hint": s.claude_hint } })
}

fn clean(key: &str, prefix: &str, name: &str) -> Result<String, AppError> {
    let k = key.trim();
    let ok = k.starts_with(prefix) && (20..=400).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_graphic());
    if !ok {
        return Err(AppError::BadRequest(format!("API key {name} không đúng dạng (bắt đầu bằng {prefix}).")));
    }
    Ok(k.to_string())
}

pub async fn set_claude(cfg: &AppConfig, key: &str) -> Result<(), AppError> {
    let k = clean(key, "sk-ant-", "Anthropic")?;
    let blob = encrypt_secret(&cfg.master_key, k.as_bytes())?;
    let hint = format!("…{}", &k[k.len() - 4..]);
    save(cfg, &Stored { claude: Some(hex::encode(blob)), claude_hint: Some(hint) })?;
    invalidate().await;
    Ok(())
}

pub async fn clear_claude(cfg: &AppConfig) -> Result<(), AppError> {
    save(cfg, &Stored::default())?;
    invalidate().await;
    Ok(())
}

/// Đăng nhập codex bằng API key. Ghi đè đăng nhập ChatGPT nên cần `confirm` khi codex đang đăng nhập.
pub async fn set_codex(st: &AppState, key: &str, confirm: bool) -> Result<(), AppError> {
    let k = clean(key, "sk-", "OpenAI")?;
    if running(&view()) {
        return Err(AppError::Conflict("Đang đăng nhập codex bằng mã thiết bị. Huỷ việc đó trước.".into()));
    }
    let current = check(&st.config, true).await;
    if !confirm && current.iter().any(|a| a.cli == "codex" && a.logged_in == Some(true)) {
        return Err(AppError::Conflict("codex đang đăng nhập. Dùng API key sẽ thay phiên hiện tại; hãy xác nhận để tiếp tục.".into()));
    }
    if codex_busy(st).await? {
        return Err(AppError::Conflict("Đang có lượt chạy codex. Chờ lượt đó xong rồi đổi cách đăng nhập.".into()));
    }
    let mut child = Command::new(&st.config.codex_bin).args(["login", "--with-api-key"])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true)
        .spawn().map_err(|e| AppError::Conflict(format!("Không chạy được codex: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(format!("{k}\n").as_bytes()).await.map_err(|e| AppError::Internal(e.to_string()))?;
    }
    let out = tokio::time::timeout(Duration::from_secs(20), child.wait_with_output()).await
        .map_err(|_| AppError::Conflict("codex không trả lời sau 20 giây.".into()))?
        .map_err(|e| AppError::Internal(e.to_string()))?;
    invalidate().await;
    if out.status.success() {
        return Ok(());
    }
    let all = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let msg = parse::last_line(&all).unwrap_or_default().replace(&k, "***");
    Err(AppError::BadRequest(format!("codex không nhận API key: {msg}")))
}
