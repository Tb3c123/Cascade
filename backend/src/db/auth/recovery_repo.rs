//! Mã khôi phục dùng một lần và thao tác xóa cấu hình đăng nhập.

use crate::error::AppError;
use rusqlite::{params, Connection};

fn map_err(ctx: &str, e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("{ctx}: {e}"))
}

/// Thay toàn bộ mã cũ (kể cả mã đã dùng) bằng danh sách mới, trong một giao dịch.
pub fn replace_codes(conn: &Connection, hashes: &[(String, String)], now: i64) -> Result<(), AppError> {
    let tx = conn.unchecked_transaction().map_err(|e| map_err("replace_codes", e))?;
    tx.execute("DELETE FROM auth_recovery_codes", []).map_err(|e| map_err("clear_codes", e))?;
    for (id, hash) in hashes {
        tx.execute(
            "INSERT INTO auth_recovery_codes (id, code_hash, created_at) VALUES (?1, ?2, ?3)",
            params![id, hash, now],
        )
        .map_err(|e| map_err("insert_code", e))?;
    }
    tx.commit().map_err(|e| map_err("replace_codes", e))
}

pub fn count_unused(conn: &Connection) -> Result<i64, AppError> {
    conn.query_row("SELECT COUNT(*) FROM auth_recovery_codes WHERE used_at IS NULL", [], |r| r.get(0))
        .map_err(|e| map_err("count_unused", e))
}

pub fn is_unused(conn: &Connection, code_hash: &str) -> Result<bool, AppError> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM auth_recovery_codes WHERE code_hash = ?1 AND used_at IS NULL)",
        params![code_hash],
        |r| r.get(0),
    )
    .map_err(|e| map_err("is_unused", e))
}

/// Đánh dấu mã đã dùng, đổi mật khẩu, tắt TOTP và thu hồi mọi phiên cũ: tất cả hoặc không gì cả.
pub fn consume_and_reset(conn: &Connection, code_hash: &str, password_hash: &str, now: i64) -> Result<(), AppError> {
    let tx = conn.unchecked_transaction().map_err(|e| map_err("consume_code", e))?;
    let used = tx
        .execute(
            "UPDATE auth_recovery_codes SET used_at = ?2 WHERE code_hash = ?1 AND used_at IS NULL",
            params![code_hash, now],
        )
        .map_err(|e| map_err("consume_code", e))?;
    if used != 1 {
        return Err(AppError::Unauthorized("Mã khôi phục không đúng hoặc đã dùng.".into()));
    }
    let updated = tx
        .execute("UPDATE auth_config SET password_hash = ?1, totp_enabled = 0 WHERE id = 1", params![password_hash])
        .map_err(|e| map_err("reset_password", e))?;
    if updated != 1 {
        return Err(AppError::Conflict("Chưa thiết lập mật khẩu ban đầu.".into()));
    }
    tx.execute("DELETE FROM sessions", []).map_err(|e| map_err("revoke_sessions", e))?;
    tx.commit().map_err(|e| map_err("consume_code", e))
}

/// Dùng cho cờ `RESET_AUTH`: chỉ đụng tới bốn bảng đăng nhập, không chạm dữ liệu khác.
pub fn wipe_auth(conn: &Connection) -> Result<(), AppError> {
    let tx = conn.unchecked_transaction().map_err(|e| map_err("wipe_auth", e))?;
    tx.execute_batch(
        "DELETE FROM auth_config; DELETE FROM sessions;
         DELETE FROM auth_passkeys; DELETE FROM auth_recovery_codes;",
    )
    .map_err(|e| map_err("wipe_auth", e))?;
    tx.commit().map_err(|e| map_err("wipe_auth", e))
}
