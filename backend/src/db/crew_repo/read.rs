//! Đọc ảnh chụp phiên Bàn tròn mới nhất của một Thread.
use super::{db_err, est_quota_pct, CrewMember, CrewMessage, CrewSession, CrewSnapshot};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};

fn session(r: &Row) -> rusqlite::Result<CrewSession> {
    Ok(CrewSession {
        id: r.get(0)?, thread_id: r.get(1)?, title: r.get(2)?, mode: r.get(3)?, status: r.get(4)?,
        reason: r.get(5)?, est_rounds: r.get(6)?, est_quota_pct: 0.0, created_at: r.get(7)?, updated_at: r.get(8)?,
    })
}

fn member(r: &Row) -> rusqlite::Result<CrewMember> {
    Ok(CrewMember {
        id: r.get(0)?, session_id: r.get(1)?, name: r.get(2)?, role: r.get(3)?, cli: r.get(4)?,
        state: r.get(5)?, worktree_branch: r.get(6)?, thinking_summary: r.get(7)?, updated_at: r.get(8)?,
    })
}

fn message(r: &Row) -> rusqlite::Result<CrewMessage> {
    Ok(CrewMessage {
        id: r.get(0)?, session_id: r.get(1)?, seq: r.get(2)?, from_name: r.get(3)?, to_name: r.get(4)?,
        kind: r.get(5)?, round_no: r.get(6)?, content: r.get(7)?, created_at: r.get(8)?,
    })
}

fn list<T>(conn: &Connection, sql: &str, id: &str, map: fn(&Row) -> rusqlite::Result<T>) -> Result<Vec<T>, AppError> {
    let mut stmt = conn.prepare(sql).map_err(db_err)?;
    let rows = stmt.query_map(params![id], map).map_err(db_err)?;
    rows.collect::<rusqlite::Result<Vec<T>>>().map_err(db_err)
}

pub(super) fn members(conn: &Connection, session_id: &str) -> Result<Vec<CrewMember>, AppError> {
    let sql = "SELECT id, session_id, name, role, cli, state, worktree_branch, thinking_summary, updated_at
               FROM crew_members WHERE session_id = ?1 ORDER BY rowid";
    list(conn, sql, session_id, member)
}

pub fn get_latest(conn: &Connection, thread_id: &str) -> Result<Option<CrewSnapshot>, AppError> {
    let found = conn.query_row(
        "SELECT id, thread_id, title, mode, status, reason, est_rounds, created_at, updated_at
         FROM crew_sessions WHERE thread_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT 1",
        params![thread_id], session,
    ).optional().map_err(db_err)?;
    let Some(mut session) = found else { return Ok(None) };
    let messages = list(conn, "SELECT id, session_id, seq, from_name, to_name, kind, round_no, content, created_at
         FROM crew_messages WHERE session_id = ?1 ORDER BY seq", &session.id, message)?;
    let members = members(conn, &session.id)?;
    session.est_quota_pct = est_quota_pct(&members, session.est_rounds);
    let usage = super::usage::for_session(conn, &session.thread_id, session.created_at)?;
    Ok(Some(CrewSnapshot { session, members, messages, usage }))
}
