//! Revert: xóa tin từ một mốc cùng chỉ mục, chặng và số đếm phiên, trong một transaction.
use super::map_err;
use crate::error::AppError;
use crate::history::{atomic, index, segments};
use rusqlite::{params, Connection};

/// Xóa tin từ `seq` trở đi. Phiên được giữ thì trừ đúng số lượt vừa xóa của chính CLI đó.
pub fn revert_from_seq(conn: &Connection, thread_id: &str, seq: i64, reset_sessions: bool) -> Result<(usize, usize), AppError> {
    atomic(conn, || delete_from(conn, thread_id, seq, reset_sessions))
}

fn delete_from(conn: &Connection, thread_id: &str, seq: i64, reset_sessions: bool) -> Result<(usize, usize), AppError> {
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
    index::remove_from_seq(conn, thread_id, seq)?;
    let deleted = conn
        .execute("DELETE FROM messages WHERE thread_id = ?1 AND seq >= ?2", params![thread_id, seq])
        .map_err(|e| map_err("revert_from_seq delete", e))?;
    segments::revert(conn, thread_id, seq, reset_sessions)?;
    Ok((deleted, if reset_sessions { touched } else { 0 }))
}
