//! SQLite persistence for active chat turns, session turn counters, and rollover.

use crate::auth::random_hex;
use crate::db::cli_session_repo;
use crate::db::thread_repo::MessageRow;
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};

fn map_err(ctx: &str, e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("{ctx}: {e}"))
}

pub fn begin_turn(
    conn: &Connection,
    thread_id: &str,
    run_id: &str,
    user_content: &str,
    cli: &str,
    now: i64,
) -> Result<(i64, String, i64), AppError> {
    if cli_session_repo::has_active_run(conn, thread_id)? {
        return Err(AppError::Conflict("Thread đang có lượt chạy, hãy đợi hoặc bấm Stop.".into()));
    }
    crate::worktree::state::ensure_ready(conn, thread_id)?;
    let user_id = format!("msg_{}", random_hex::<8>()?);
    let asst_id = format!("msg_{}", random_hex::<8>()?);
    let max_seq: i64 = conn
        .query_row("SELECT COALESCE(MAX(seq), 0) FROM messages WHERE thread_id = ?1", params![thread_id], |r| r.get(0))
        .map_err(|e| map_err("max_seq", e))?;
    let user_seq = max_seq + 1;
    let asst_seq = max_seq + 2;
    conn.execute(
        "INSERT INTO messages (id, thread_id, seq, run_id, role, cli, content, status, created_at)
         VALUES (?1, ?2, ?3, ?4, 'user', NULL, ?5, 'complete', ?6)",
        params![user_id, thread_id, user_seq, run_id, user_content, now],
    )
    .map_err(|e| map_err("insert user msg", e))?;
    conn.execute(
        "INSERT INTO messages (id, thread_id, seq, run_id, role, cli, content, status, created_at)
         VALUES (?1, ?2, ?3, ?4, 'assistant', ?5, '', 'streaming', ?6)",
        params![asst_id, thread_id, asst_seq, run_id, cli, now],
    )
    .map_err(|e| map_err("insert assistant msg", e))?;
    conn.execute("UPDATE threads SET updated_at = ?2 WHERE id = ?1", params![thread_id, now])
        .map_err(|e| map_err("touch thread", e))?;
    Ok((user_seq, asst_id, asst_seq))
}

pub fn finish_assistant_message(
    conn: &Connection,
    msg_id: &str,
    cli: &str,
    content: &str,
    status: &str,
    now: i64,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE messages SET cli = ?2, content = ?3, status = ?4 WHERE id = ?1",
        params![msg_id, cli, content, status],
    )
    .map_err(|e| map_err("finish_assistant_message", e))?;
    conn.execute(
        "UPDATE threads SET updated_at = ?2 WHERE id = (SELECT thread_id FROM messages WHERE id = ?1)",
        params![msg_id, now],
    )
    .map_err(|e| map_err("touch thread on finish", e))?;
    Ok(())
}

pub fn upsert_session_progress(
    conn: &Connection,
    thread_id: &str,
    cli: &str,
    native_id: &str,
    last_seq: i64,
    add_bytes: i64,
    now: i64,
) -> Result<i64, AppError> {
    conn.execute(
        "INSERT INTO thread_cli_sessions
         (thread_id, cli, native_id, created_by_app, last_message_seq, turn_count, est_bytes, updated_at)
         VALUES (?1, ?2, ?3, 1, ?4, 1, ?5, ?6)
         ON CONFLICT(thread_id, cli) DO UPDATE SET
           native_id = excluded.native_id,
           last_message_seq = excluded.last_message_seq,
           turn_count = thread_cli_sessions.turn_count + 1,
           est_bytes = thread_cli_sessions.est_bytes + excluded.est_bytes,
           updated_at = excluded.updated_at",
        params![thread_id, cli, native_id, last_seq, add_bytes.max(0), now],
    )
    .map_err(|e| map_err("upsert_session_progress", e))?;
    crate::db::ledger_repo::record(conn, thread_id, cli)?;
    conn.query_row(
        "SELECT turn_count FROM thread_cli_sessions WHERE thread_id = ?1 AND cli = ?2",
        params![thread_id, cli],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| map_err("read session counters", e))?
    .ok_or_else(|| AppError::Internal("session counters missing".into()))
}

/// Xóa tin từ `seq` trở đi. Phiên được giữ thì trừ đúng số lượt vừa xóa của chính CLI đó.
pub fn revert_from_seq(conn: &Connection, thread_id: &str, seq: i64, reset_sessions: bool) -> Result<(usize, usize), AppError> {
    let touched = if reset_sessions {
        conn.execute("DELETE FROM thread_cli_sessions WHERE thread_id = ?1", params![thread_id])
    } else {
        conn.execute(
            "UPDATE thread_cli_sessions AS s SET
               last_message_seq = MIN(last_message_seq, (SELECT MAX(seq) FROM messages WHERE thread_id = ?1 AND seq < ?2)),
               turn_count = MAX(0, turn_count - (SELECT COUNT(*) FROM messages m WHERE m.thread_id = ?1 AND m.seq >= ?2
                 AND m.seq <= s.last_message_seq AND m.role = 'assistant' AND m.cli = s.cli))
             WHERE thread_id = ?1",
            params![thread_id, seq],
        )
    }.map_err(|e| map_err("revert_from_seq sessions", e))?;
    conn.execute("UPDATE thread_cli_sessions SET ctx_turn = MIN(ctx_turn, turn_count) WHERE thread_id = ?1", params![thread_id])
        .map_err(|e| map_err("revert_from_seq ctx_turn", e))?;
    let deleted = conn
        .execute("DELETE FROM messages WHERE thread_id = ?1 AND seq >= ?2", params![thread_id, seq])
        .map_err(|e| map_err("revert_from_seq delete", e))?;
    Ok((deleted, if reset_sessions { touched } else { 0 }))
}

/// `before_seq`: chỉ lấy tin trước mốc này, để tin của lượt đang chạy không lọt vào phần tóm tắt.
pub fn recent_messages(conn: &Connection, thread_id: &str, before_seq: Option<i64>, limit: usize) -> Result<Vec<MessageRow>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, thread_id, seq, run_id, role, cli, content, status, created_at FROM messages
         WHERE thread_id = ?1 AND seq < ?2 AND status IN ('complete','cancelled') ORDER BY seq DESC LIMIT ?3",
    ).map_err(|e| map_err("prepare recent_messages", e))?;
    let mut rows = stmt.query_map(params![thread_id, before_seq.unwrap_or(i64::MAX), limit.clamp(1, 50) as i64], |r| {
        Ok(MessageRow {
            id: r.get(0)?, thread_id: r.get(1)?, seq: r.get(2)?, run_id: r.get(3)?, role: r.get(4)?,
            cli: r.get(5)?, content: r.get(6)?, status: r.get(7)?, created_at: r.get(8)?,
        })
    }).map_err(|e| map_err("query recent_messages", e))?.collect::<Result<Vec<_>, _>>().map_err(|e| map_err("collect recent_messages", e))?;
    rows.reverse();
    Ok(rows)
}
