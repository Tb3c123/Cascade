//! Tài khoản GitHub/Google đã liên kết và cấu hình OAuth do người dùng tự nhập.

use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct LinkedAccount {
    pub provider: String,
    #[serde(skip_serializing)]
    pub provider_sub: String,
    pub handle: String,
    pub avatar_url: Option<String>,
    pub linked_at: i64,
}

#[derive(Clone, Debug)]
pub struct OauthConfig {
    pub client_id: String,
    pub client_secret_enc: Option<Vec<u8>>,
}

fn map_err(ctx: &str, e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("{ctx}: {e}"))
}

pub fn list_linked(conn: &Connection) -> Result<Vec<LinkedAccount>, AppError> {
    let mut stmt = conn
        .prepare("SELECT provider, provider_sub, handle, avatar_url, linked_at FROM auth_linked_accounts ORDER BY provider")
        .map_err(|e| map_err("list_linked", e))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(LinkedAccount {
                provider: r.get(0)?,
                provider_sub: r.get(1)?,
                handle: r.get(2)?,
                avatar_url: r.get(3)?,
                linked_at: r.get(4)?,
            })
        })
        .map_err(|e| map_err("list_linked", e))?;
    rows.collect::<Result<_, _>>().map_err(|e| map_err("list_linked", e))
}

pub fn get_linked(conn: &Connection, provider: &str) -> Result<Option<LinkedAccount>, AppError> {
    Ok(list_linked(conn)?.into_iter().find(|a| a.provider == provider))
}

pub fn upsert_linked(conn: &Connection, a: &LinkedAccount) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO auth_linked_accounts (provider, provider_sub, handle, avatar_url, linked_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(provider) DO UPDATE SET provider_sub = excluded.provider_sub,
           handle = excluded.handle, avatar_url = excluded.avatar_url, linked_at = excluded.linked_at",
        params![a.provider, a.provider_sub, a.handle, a.avatar_url, a.linked_at],
    )
    .map_err(|e| map_err("upsert_linked", e))?;
    Ok(())
}

pub fn delete_linked(conn: &Connection, provider: &str) -> Result<bool, AppError> {
    conn.execute("DELETE FROM auth_linked_accounts WHERE provider = ?1", params![provider])
        .map(|n| n > 0)
        .map_err(|e| map_err("delete_linked", e))
}

pub fn get_config(conn: &Connection, provider: &str) -> Result<Option<OauthConfig>, AppError> {
    conn.query_row(
        "SELECT client_id, client_secret_enc FROM auth_oauth_config WHERE provider = ?1",
        params![provider],
        |r| Ok(OauthConfig { client_id: r.get(0)?, client_secret_enc: r.get(1)? }),
    )
    .optional()
    .map_err(|e| map_err("get_oauth_config", e))
}

/// Không gửi secret mới thì giữ secret cũ, trừ khi `client_id` đổi (secret cũ không còn khớp).
pub fn put_config(conn: &Connection, provider: &str, client_id: &str, secret: Option<&[u8]>, now: i64) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO auth_oauth_config (provider, client_id, client_secret_enc, updated_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(provider) DO UPDATE SET
           client_secret_enc = CASE
             WHEN excluded.client_secret_enc IS NOT NULL THEN excluded.client_secret_enc
             WHEN auth_oauth_config.client_id = excluded.client_id THEN auth_oauth_config.client_secret_enc
             ELSE NULL END,
           client_id = excluded.client_id, updated_at = excluded.updated_at",
        params![provider, client_id, secret, now],
    )
    .map_err(|e| map_err("put_oauth_config", e))?;
    Ok(())
}
