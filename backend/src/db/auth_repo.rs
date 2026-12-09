//! SQLite persistence for auth config, revocable sessions, and brute-force attempts.

use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};

#[derive(Clone, Debug)]
pub struct AuthConfigRow {
    pub password_hash: String,
    pub totp_secret_enc: Vec<u8>,
    pub totp_enabled: bool,
    pub last_totp_step: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct SessionRow {
    pub token_hash: String,
    pub csrf_hash: String,
    pub stage: String,
    pub expires_at: i64,
}

fn map_err(ctx: &str, e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("{ctx}: {e}"))
}

pub fn get_auth_config(conn: &Connection) -> Result<Option<AuthConfigRow>, AppError> {
    conn.query_row(
        "SELECT password_hash, totp_secret_enc, totp_enabled, last_totp_step
         FROM auth_config WHERE id = 1",
        [],
        |r| {
            Ok(AuthConfigRow {
                password_hash: r.get(0)?,
                totp_secret_enc: r.get(1)?,
                totp_enabled: r.get::<_, i64>(2)? == 1,
                last_totp_step: r.get(3)?,
            })
        },
    )
    .optional()
    .map_err(|e| map_err("get_auth_config", e))
}

pub fn insert_auth_config(
    conn: &Connection,
    password_hash: &str,
    totp_secret_enc: &[u8],
    created_at: i64,
) -> Result<(), AppError> {
    let rows = conn
        .execute(
            "INSERT OR IGNORE INTO auth_config
             (id, password_hash, totp_secret_enc, totp_enabled, created_at)
             VALUES (1, ?1, ?2, 0, ?3)",
            params![password_hash, totp_secret_enc, created_at],
        )
        .map_err(|e| map_err("insert_auth_config", e))?;
    if rows == 0 {
        return Err(AppError::Conflict("Thiết lập bảo mật đã tồn tại.".to_string()));
    }
    Ok(())
}

pub fn update_totp_step(conn: &Connection, step: i64, enable: bool) -> Result<(), AppError> {
    let flag = if enable { 1 } else { 0 };
    conn.execute(
        "UPDATE auth_config
         SET totp_enabled = CASE WHEN ?1 = 1 THEN 1 ELSE totp_enabled END,
             last_totp_step = ?2
         WHERE id = 1",
        params![flag, step],
    )
    .map_err(|e| map_err("update_totp_step", e))?;
    Ok(())
}

pub fn insert_session(
    conn: &Connection,
    token_hash: &str,
    csrf_hash: &str,
    stage: &str,
    now: i64,
    expires_at: i64,
) -> Result<(), AppError> {
    conn.execute(
        "DELETE FROM sessions WHERE expires_at <= ?1",
        params![now],
    )
    .map_err(|e| map_err("prune_sessions", e))?;
    conn.execute(
        "INSERT INTO sessions (token_hash, csrf_hash, stage, created_at, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![token_hash, csrf_hash, stage, now, expires_at],
    )
    .map_err(|e| map_err("insert_session", e))?;
    Ok(())
}

pub fn get_session(conn: &Connection, token_hash: &str) -> Result<Option<SessionRow>, AppError> {
    conn.query_row(
        "SELECT token_hash, csrf_hash, stage, expires_at
         FROM sessions WHERE token_hash = ?1",
        params![token_hash],
        |r| {
            Ok(SessionRow {
                token_hash: r.get(0)?,
                csrf_hash: r.get(1)?,
                stage: r.get(2)?,
                expires_at: r.get(3)?,
            })
        },
    )
    .optional()
    .map_err(|e| map_err("get_session", e))
}

pub fn delete_session(conn: &Connection, token_hash: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM sessions WHERE token_hash = ?1", params![token_hash])
        .map_err(|e| map_err("delete_session", e))?;
    Ok(())
}

pub fn delete_all_sessions(conn: &Connection) -> Result<(), AppError> {
    conn.execute("DELETE FROM sessions", [])
        .map_err(|e| map_err("delete_all_sessions", e))?;
    Ok(())
}
