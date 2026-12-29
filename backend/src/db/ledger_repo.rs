//! Sổ phiên gốc do Cascade tạo: không mất khi xoá luồng hay ghi đè, nên nhận ra phiên mồ côi.

use crate::error::AppError;
use crate::db::cli_session_repo::{list_cli_sessions, CliSessionRow};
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
    crate::db::lifecycle_repo::touch(conn, thread_id, cli)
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
    for table in ["thread_cli_sessions", "native_session_ledger", "native_session_lifecycle"] {
        conn.execute(&format!("DELETE FROM {table} WHERE cli = ?1 AND native_id = ?2"), params![cli, native_id]).map_err(map_err)?;
    }
    Ok(())
}

/// Phiên cần dọn khi xoá thread: phiên đang gắn, cộng phiên sổ ghi cho thread mà không còn gắn ở đâu
/// (đã được làm mới tự động hoặc bị Revert gỡ). Phiên đang gắn với thread khác thì giữ.
pub fn owned_sessions(conn: &Connection, thread_id: &str) -> Result<Vec<CliSessionRow>, AppError> {
    let mut out = list_cli_sessions(conn, thread_id)?;
    let mut stmt = conn.prepare(
        "SELECT l.cli, l.native_id FROM native_session_ledger l WHERE l.thread_id = ?1 AND NOT EXISTS
           (SELECT 1 FROM thread_cli_sessions s WHERE s.cli = l.cli AND s.native_id = l.native_id)",
    ).map_err(map_err)?;
    let rows = stmt.query_map(params![thread_id], |r| Ok(CliSessionRow {
        thread_id: thread_id.to_string(), cli: r.get(0)?, native_id: r.get(1)?, created_by_app: true,
        last_message_seq: None, turn_count: 0, est_bytes: 0, updated_at: 0, ctx_tokens: None, ctx_hash: None, ctx_turn: 0,
    })).map_err(map_err)?;
    for row in rows {
        out.push(row.map_err(map_err)?);
    }
    Ok(out)
}
