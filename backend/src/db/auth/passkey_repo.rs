//! Lưu khóa công khai WebAuthn (ES256) của từng thiết bị.

use crate::error::AppError;
use rusqlite::{params, Connection, ErrorCode, OptionalExtension, Row};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct PasskeyItem {
    pub cred_id: String,
    pub label: String,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct PasskeyKey {
    pub public_key_spki: Vec<u8>,
    pub sign_count: i64,
}

fn map_err(ctx: &str, e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("{ctx}: {e}"))
}

fn item(r: &Row) -> rusqlite::Result<PasskeyItem> {
    Ok(PasskeyItem { cred_id: r.get(0)?, label: r.get(1)?, created_at: r.get(2)?, last_used_at: r.get(3)? })
}

pub fn list(conn: &Connection) -> Result<Vec<PasskeyItem>, AppError> {
    let mut stmt = conn
        .prepare("SELECT cred_id, label, created_at, last_used_at FROM auth_passkeys ORDER BY created_at, cred_id")
        .map_err(|e| map_err("list_passkeys", e))?;
    let rows = stmt.query_map([], item).map_err(|e| map_err("list_passkeys", e))?;
    rows.collect::<Result<_, _>>().map_err(|e| map_err("list_passkeys", e))
}

pub fn count(conn: &Connection) -> Result<i64, AppError> {
    conn.query_row("SELECT COUNT(*) FROM auth_passkeys", [], |r| r.get(0)).map_err(|e| map_err("count_passkeys", e))
}

pub fn insert(conn: &Connection, cred_id: &str, label: &str, spki: &[u8], now: i64) -> Result<PasskeyItem, AppError> {
    conn.execute(
        "INSERT INTO auth_passkeys (cred_id, label, public_key_spki, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![cred_id, label, spki, now],
    )
    .map_err(|e| match e.sqlite_error_code() {
        Some(ErrorCode::ConstraintViolation) => AppError::Conflict("Passkey này đã được đăng ký.".into()),
        _ => map_err("insert_passkey", e),
    })?;
    Ok(PasskeyItem { cred_id: cred_id.into(), label: label.into(), created_at: now, last_used_at: None })
}

pub fn get_key(conn: &Connection, cred_id: &str) -> Result<Option<PasskeyKey>, AppError> {
    conn.query_row(
        "SELECT public_key_spki, sign_count FROM auth_passkeys WHERE cred_id = ?1",
        params![cred_id],
        |r| Ok(PasskeyKey { public_key_spki: r.get(0)?, sign_count: r.get(1)? }),
    )
    .optional()
    .map_err(|e| map_err("get_passkey", e))
}

pub fn mark_used(conn: &Connection, cred_id: &str, sign_count: i64, now: i64) -> Result<(), AppError> {
    conn.execute(
        "UPDATE auth_passkeys SET sign_count = ?2, last_used_at = ?3 WHERE cred_id = ?1",
        params![cred_id, sign_count, now],
    )
    .map_err(|e| map_err("mark_passkey_used", e))?;
    Ok(())
}

pub fn delete(conn: &Connection, cred_id: &str) -> Result<bool, AppError> {
    conn.execute("DELETE FROM auth_passkeys WHERE cred_id = ?1", params![cred_id])
        .map(|n| n > 0)
        .map_err(|e| map_err("delete_passkey", e))
}
