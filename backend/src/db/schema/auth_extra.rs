//! Bảng cho Passkey, mã khôi phục, tài khoản liên kết và cấu hình OAuth tùy chọn.
use crate::error::AppError;
use rusqlite::Connection;

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS auth_recovery_codes (
          id TEXT PRIMARY KEY,
          code_hash TEXT NOT NULL UNIQUE,
          used_at INTEGER,
          created_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS auth_passkeys (
          cred_id TEXT PRIMARY KEY,
          label TEXT NOT NULL,
          public_key_spki BLOB NOT NULL,
          sign_count INTEGER NOT NULL DEFAULT 0,
          created_at INTEGER NOT NULL,
          last_used_at INTEGER
        );
        CREATE TABLE IF NOT EXISTS auth_linked_accounts (
          provider TEXT PRIMARY KEY CHECK (provider IN ('github','google')),
          provider_sub TEXT NOT NULL,
          handle TEXT NOT NULL,
          avatar_url TEXT,
          linked_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS auth_oauth_config (
          provider TEXT PRIMARY KEY CHECK (provider IN ('github','google')),
          client_id TEXT NOT NULL,
          client_secret_enc BLOB,
          updated_at INTEGER NOT NULL
        );",
    )
    .map_err(|e| AppError::Internal(format!("init auth_extra: {e}")))
}
