//! Sổ phiên gốc do Cascade tạo: không mất khi xoá luồng hay ghi đè, nên nhận ra phiên mồ côi.

use crate::error::AppError;
use rusqlite::{params, Connection};
use std::collections::{HashMap, HashSet};

type Key = (String, String);

pub struct Link { pub thread_id: String, pub title: String, pub running: bool }

fn map_err(e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("ledger: {e}"))
}

/// Tạo bảng và nạp các phiên Cascade đã tạo trước đó.
pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS native_session_ledger (
           cli TEXT NOT NULL, native_id TEXT NOT NULL, thread_id TEXT, created_at INTEGER NOT NULL,
           PRIMARY KEY (cli, native_id));
         INSERT OR IGNORE INTO native_session_ledger
           SELECT cli, native_id, thread_id, updated_at FROM thread_cli_sessions WHERE created_by_app = 1;",
    ).map_err(map_err)
}

pub fn record(conn: &Connection, thread_id: &str, cli: &str) -> Result<(), AppError> {
    conn.execute(
        "INSERT OR IGNORE INTO native_session_ledger
         SELECT cli, native_id, thread_id, updated_at FROM thread_cli_sessions
         WHERE thread_id = ?1 AND cli = ?2 AND created_by_app = 1",
        params![thread_id, cli],
    ).map_err(map_err)?;
    Ok(())
}

pub fn known(conn: &Connection) -> Result<HashSet<Key>, AppError> {
    let mut stmt = conn.prepare("SELECT cli, native_id FROM native_session_ledger").map_err(map_err)?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(map_err)?;
    rows.collect::<Result<_, _>>().map_err(map_err)
}

pub fn links(conn: &Connection) -> Result<HashMap<Key, Link>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT s.cli, s.native_id, t.id, t.title, EXISTS(SELECT 1 FROM messages m WHERE m.thread_id = t.id
           AND m.role = 'assistant' AND m.status IN ('pending','streaming'))
         FROM thread_cli_sessions s JOIN threads t ON t.id = s.thread_id",
    ).map_err(map_err)?;
    let rows = stmt.query_map([], |r| {
        Ok(((r.get(0)?, r.get(1)?), Link { thread_id: r.get(2)?, title: r.get(3)?, running: r.get::<_, i64>(4)? != 0 }))
    }).map_err(map_err)?;
    rows.collect::<Result<_, _>>().map_err(map_err)
}

/// Sau khi xoá tệp: gỡ liên kết để lượt sau mở phiên mới. Tin nhắn Cascade giữ nguyên.
pub fn forget(conn: &Connection, cli: &str, native_id: &str) -> Result<(), AppError> {
    for table in ["thread_cli_sessions", "native_session_ledger"] {
        conn.execute(&format!("DELETE FROM {table} WHERE cli = ?1 AND native_id = ?2"), params![cli, native_id]).map_err(map_err)?;
    }
    Ok(())
}
