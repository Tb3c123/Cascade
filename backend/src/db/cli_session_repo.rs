//! SQLite repository for per-thread native CLI session mappings and run state.

use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::HashSet;

#[derive(Clone, Debug, Serialize)]
pub struct CliSessionRow {
    pub thread_id: String,
    pub cli: String,
    pub native_id: String,
    pub created_by_app: bool,
    pub last_message_seq: Option<i64>,
    pub turn_count: i64,
    pub est_bytes: i64,
    pub updated_at: i64,
    /// Ngữ cảnh ở lần gọi model gần nhất; `None` = CLI không đo được.
    pub ctx_tokens: Option<i64>,
    #[serde(skip)]
    pub ctx_hash: Option<String>,
    /// `turn_count` lúc gửi khối ngữ cảnh gần nhất.
    #[serde(skip)]
    pub ctx_turn: i64,
}

fn map_err(ctx: &str, e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("{ctx}: {e}"))
}

pub fn has_active_run(conn: &Connection, thread_id: &str) -> Result<bool, AppError> {
    Ok(active_run_id(conn, thread_id)?.is_some())
}

pub fn active_run_id(conn: &Connection, thread_id: &str) -> Result<Option<String>, AppError> {
    conn.query_row(
        "SELECT run_id FROM messages WHERE thread_id = ?1 AND role = 'assistant'
         AND status IN ('pending','streaming') ORDER BY seq DESC LIMIT 1",
        params![thread_id], |r| r.get(0),
    ).optional().map_err(|e| map_err("active_run_id", e))
}

/// All thread ids that currently have a pending/streaming assistant message.
pub fn active_run_thread_ids(conn: &Connection) -> Result<HashSet<String>, AppError> {
    let mut stmt = conn
        .prepare("SELECT DISTINCT thread_id FROM messages WHERE role = 'assistant' AND status IN ('pending','streaming')")
        .map_err(|e| map_err("prepare active_run_thread_ids", e))?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(|e| map_err("query active_run_thread_ids", e))?;
    rows.collect::<Result<HashSet<_>, _>>().map_err(|e| map_err("collect active_run_thread_ids", e))
}

pub const INTERRUPTED_NOTE: &str = "⚠️ Lượt này bị ngắt vì máy chủ khởi động lại. Nhắn \"tiếp tục\" để làm tiếp.";

/// Chỉ gọi lúc khởi động: không tiến trình CLI nào sống sót qua restart.
pub fn fail_interrupted_runs(conn: &Connection) -> Result<usize, AppError> {
    conn.execute(
        "UPDATE messages SET status = 'failed', content = TRIM(content || char(10, 10) || ?1, char(10))
         WHERE role = 'assistant' AND status IN ('pending','streaming')",
        params![INTERRUPTED_NOTE],
    ).map_err(|e| map_err("fail_interrupted_runs", e))
}

pub fn list_cli_sessions(conn: &Connection, thread_id: &str) -> Result<Vec<CliSessionRow>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT thread_id, cli, native_id, created_by_app, last_message_seq,
                    turn_count, est_bytes, updated_at, ctx_hash, COALESCE(ctx_turn, 0), ctx_tokens
             FROM thread_cli_sessions WHERE thread_id = ?1 ORDER BY cli",
        )
        .map_err(|e| map_err("prepare list_cli_sessions", e))?;
    let rows = stmt
        .query_map(params![thread_id], |r| {
            Ok(CliSessionRow {
                thread_id: r.get(0)?,
                cli: r.get(1)?,
                native_id: r.get(2)?,
                created_by_app: r.get::<_, i64>(3)? == 1,
                last_message_seq: r.get(4)?,
                turn_count: r.get(5)?,
                est_bytes: r.get(6)?,
                updated_at: r.get(7)?,
                ctx_hash: r.get(8)?,
                ctx_turn: r.get(9)?,
                ctx_tokens: r.get(10)?,
            })
        })
        .map_err(|e| map_err("query list_cli_sessions", e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| map_err("collect list_cli_sessions", e))
}

/// Gắn phiên khác thì mọi số đếm bắt đầu lại; gắn lại đúng phiên đang dùng thì giữ nguyên.
pub fn attach_cli_session(
    conn: &Connection,
    thread_id: &str,
    cli: &str,
    native_id: &str,
    created_by_app: bool,
    now: i64,
) -> Result<(), AppError> {
    let flag = if created_by_app { 1 } else { 0 };
    conn.execute(
        "INSERT INTO thread_cli_sessions
         (thread_id, cli, native_id, created_by_app, turn_count, est_bytes, updated_at)
         VALUES (?1, ?2, ?3, ?4, 0, 0, ?5)
         ON CONFLICT(thread_id, cli) DO UPDATE SET
           ctx_tokens = CASE WHEN native_id = excluded.native_id THEN ctx_tokens END,
           ctx_hash = CASE WHEN native_id = excluded.native_id THEN ctx_hash END,
           ctx_turn = CASE WHEN native_id = excluded.native_id THEN ctx_turn ELSE 0 END,
           last_message_seq = CASE WHEN native_id = excluded.native_id THEN last_message_seq END,
           turn_count = CASE WHEN native_id = excluded.native_id THEN turn_count ELSE 0 END,
           est_bytes = CASE WHEN native_id = excluded.native_id THEN est_bytes ELSE 0 END,
           native_id = excluded.native_id,
           created_by_app = excluded.created_by_app,
           updated_at = excluded.updated_at",
        params![thread_id, cli, native_id, flag, now],
    )
    .map_err(|e| map_err("attach_cli_session", e))?;
    if created_by_app { Ok(()) } else { crate::db::lifecycle_repo::freeze(conn, cli, native_id) }
}

pub fn reset_app_cli_sessions(
    conn: &Connection,
    thread_id: &str,
    cli_filter: Option<&str>,
) -> Result<Vec<String>, AppError> {
    let sessions = list_cli_sessions(conn, thread_id)?;
    let mut reset = Vec::new();
    for s in sessions {
        if !s.created_by_app || cli_filter.is_some_and(|t| t != s.cli) {
            continue;
        }
        conn.execute(
            "DELETE FROM thread_cli_sessions WHERE thread_id = ?1 AND cli = ?2 AND created_by_app = 1",
            params![thread_id, s.cli],
        )
        .map_err(|e| map_err("reset_app_cli_sessions", e))?;
        reset.push(s.cli);
    }
    Ok(reset)
}
