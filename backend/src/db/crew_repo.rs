//! Lưu trữ Bàn tròn (Crew) và luật trần 2 vòng trao đổi ngang hàng.
mod models;
mod read;
mod summary;
mod usage;
pub use models::*;
pub use read::get_latest;
pub use summary::latest_by_task;
pub use usage::{CrewCliUsage, CrewUsage};

use crate::auth::random_hex;
use crate::error::AppError;
use rusqlite::{params, Connection};

const MAX_P2P_ROUNDS: i64 = 2;

fn db_err(e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("crew db: {e}"))
}

fn one_of(value: &str, allowed: &[&str], label: &str) -> Result<(), AppError> {
    if allowed.contains(&value) {
        return Ok(());
    }
    Err(AppError::BadRequest(format!("{label} không hợp lệ: {value} (chỉ nhận {}).", allowed.join(", "))))
}

fn check_cli(cli: &str) -> Result<(), AppError> {
    one_of(cli, &["agy", "claude", "codex"], "CLI")
}

pub fn propose(conn: &Connection, thread_id: &str, input: PlanInput, now: i64) -> Result<(), AppError> {
    if input.title.trim().is_empty() || input.members.is_empty() {
        return Err(AppError::BadRequest("Kế hoạch cần tiêu đề và ít nhất 1 thành viên.".into()));
    }
    let tx = conn.unchecked_transaction().map_err(db_err)?;
    tx.execute(
        "UPDATE crew_sessions SET status = 'cancelled', updated_at = ?2 WHERE thread_id = ?1 AND status = 'proposed'",
        params![thread_id, now],
    ).map_err(db_err)?;
    let sid = format!("crew_{}", random_hex::<8>()?);
    tx.execute(
        "INSERT INTO crew_sessions (id, thread_id, title, mode, reason, est_rounds, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![sid, thread_id, input.title.trim(), input.mode.as_deref().unwrap_or("crew"),
            input.reason, input.est_rounds.unwrap_or(6), now],
    ).map_err(db_err)?;
    let mut names: Vec<String> = Vec::new();
    for m in input.members {
        check_cli(&m.cli)?;
        let name = m.name.as_deref().map(|n| n.trim().trim_start_matches('@')).filter(|n| !n.is_empty())
            .unwrap_or_else(|| default_member_name(&m.role)).to_string();
        if names.iter().any(|n| n.to_lowercase() == name.to_lowercase()) {
            return Err(AppError::BadRequest(format!("Tên thành viên bị trùng: {name}.")));
        }
        tx.execute(
            "INSERT INTO crew_members (id, session_id, name, role, cli, worktree_branch, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![format!("cm_{}", random_hex::<8>()?), sid, name, m.role, m.cli, m.worktree_branch, now],
        ).map_err(db_err)?;
        names.push(name);
    }
    tx.commit().map_err(db_err)
}

/// Chỉ cho: proposed → active|cancelled, active → done|cancelled.
pub fn set_status(conn: &Connection, thread_id: &str, session_id: &str, status: &str, now: i64) -> Result<(), AppError> {
    let from = match status {
        "active" => "'proposed'",
        "done" => "'active'",
        "cancelled" => "'proposed','active'",
        _ => return Err(AppError::BadRequest(format!("Trạng thái không hợp lệ: {status}."))),
    };
    let sql = format!("UPDATE crew_sessions SET status = ?3, updated_at = ?4 WHERE id = ?1 AND thread_id = ?2 AND status IN ({from})");
    if conn.execute(&sql, params![session_id, thread_id, status, now]).map_err(db_err)? == 0 {
        return Err(AppError::Conflict("Phiên Bàn tròn không ở trạng thái cho phép thao tác này.".into()));
    }
    Ok(())
}

pub fn update_member(conn: &Connection, session_id: &str, name: &str, patch: MemberPatch, now: i64) -> Result<(), AppError> {
    if let Some(s) = &patch.state {
        one_of(s, &["working", "standby", "done", "error"], "Trạng thái ghế")?;
    }
    if let Some(c) = &patch.cli {
        check_cli(c)?;
    }
    let changed = conn.execute(
        "UPDATE crew_members SET state = COALESCE(?3, state), cli = COALESCE(?4, cli),
           worktree_branch = COALESCE(?5, worktree_branch), thinking_summary = COALESCE(?6, thinking_summary),
           updated_at = ?7 WHERE session_id = ?1 AND LOWER(name) = LOWER(?2)",
        params![session_id, name, patch.state, patch.cli, patch.worktree_branch, patch.thinking_summary, now],
    ).map_err(db_err)?;
    if changed == 0 {
        return Err(AppError::NotFound(format!("Không có thành viên {name} trong phiên.")));
    }
    Ok(())
}

/// Chuẩn hóa "@marcus" → "Marcus"; tên lạ bị từ chối để không lách được trần 2 vòng.
fn resolve_name(conn: &Connection, session_id: &str, raw: &str) -> Result<String, AppError> {
    let name = raw.trim().trim_start_matches('@').to_lowercase();
    if name == LEAD.to_lowercase() {
        return Ok(LEAD.into());
    }
    read::members(conn, session_id)?.into_iter().map(|m| m.name).find(|n| n.to_lowercase() == name)
        .ok_or_else(|| AppError::BadRequest(format!("Không có thành viên {raw} trong phiên.")))
}

/// Trả về tin đã ghi và cờ `escalated`. Gọi trong `Db::run` nên đếm + ghi không bị chen ngang.
pub fn post_message(conn: &Connection, session_id: &str, from_name: &str, to_name: &str, kind: &str, content: &str, now: i64) -> Result<(CrewMessage, bool), AppError> {
    one_of(kind, &["assign", "handoff", "bugfix", "escalate", "thinking", "done"], "Loại tin")?;
    let from = resolve_name(conn, session_id, from_name)?;
    let mut to = resolve_name(conn, session_id, to_name)?;
    let (mut kind, mut content, mut round_no, mut escalated) = (kind.to_string(), content.to_string(), 1, false);
    // `thinking`/`done` chỉ là báo trạng thái, không tính là trao đổi chéo.
    if (kind == "bugfix" || kind == "handoff") && from != LEAD && to != LEAD && from != to {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM crew_messages WHERE session_id = ?1 AND kind = 'bugfix'
             AND ((from_name = ?2 AND to_name = ?3) OR (from_name = ?3 AND to_name = ?2))",
            params![session_id, from, to], |r| r.get(0),
        ).map_err(db_err)?;
        round_no = if kind == "bugfix" { count + 1 } else { count.max(1) };
        if count >= MAX_P2P_ROUNDS {
            content = format!("[Leo thang 2 vòng] {content}");
            (to, kind, round_no, escalated) = (LEAD.into(), "escalate".into(), count + 1, true);
        }
    }
    content = cap_content(content);
    let seq: i64 = conn.query_row("SELECT COALESCE(MAX(seq), 0) + 1 FROM crew_messages WHERE session_id = ?1",
        params![session_id], |r| r.get(0)).map_err(db_err)?;
    let msg = CrewMessage { id: format!("cmsg_{}", random_hex::<8>()?), session_id: session_id.into(), seq,
        from_name: from, to_name: to, kind, round_no, content, created_at: now };
    conn.execute(
        "INSERT INTO crew_messages (id, session_id, seq, from_name, to_name, kind, round_no, content, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![msg.id, msg.session_id, msg.seq, msg.from_name, msg.to_name, msg.kind, msg.round_no, msg.content, msg.created_at],
    ).map_err(db_err)?;
    if msg.kind == "done" && msg.from_name == LEAD {
        conn.execute(
            "UPDATE crew_sessions SET status = 'done', updated_at = ?2 WHERE id = ?1 AND status IN ('proposed', 'active')",
            params![session_id, now],
        ).map_err(db_err)?;
    }
    Ok((msg, escalated))
}
