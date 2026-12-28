//! Hàng đợi lượt chạy cho Agent của máy khác (phía Host): nhận việc nguyên tử, lease và chốt.
use super::runs::{self, Run};
use super::Issue;
use crate::db::rooms::{err, list};
use crate::error::AppError;
use rusqlite::{params, Connection};
use serde::Serialize;

pub const LEASE_SECS: i64 = 90;

/// Dấu vân tay phần nội dung người duyệt đã đọc.
pub fn issue_content_hash(title: &str, description: &str, branch: &str) -> String {
    crate::auth::sha256_hex(&format!("{title}\n---\n{description}\n---\n{branch}"))
}

/// Vân tay v2 trên mảng JSON chuẩn: không lẫn ranh giới trường; không gồm CLI, trạng thái, người phụ trách.
#[allow(clippy::too_many_arguments)]
pub fn content_hash_v2(kind: &str, room_id: &str, id: &str, title: &str, body: &str, project_id: &str, repo: &str, base: &str, push_mode: &str) -> String {
    let parts = serde_json::json!(["v2", kind, room_id, id, title, body, project_id, repo, base, push_mode]);
    crate::auth::sha256_hex(&parts.to_string())
}

/// Ghi chú của lượt nằm trong mô tả gửi đi, nên người duyệt đọc được và content hash bao luôn nó.
pub fn with_note(description: &str, note: &str) -> String {
    if note.is_empty() {
        return description.to_string();
    }
    format!("{description}\n\n## Ghi chú bổ sung\n{note}")
}

pub fn note(conn: &Connection, id: &str) -> Result<String, AppError> {
    conn.query_row("SELECT note FROM team_issue_runs WHERE id = ?1", [id], |r| r.get(0)).map_err(err)
}

#[derive(Debug, Serialize)]
pub struct QueuedRun {
    pub run_id: String,
    pub issue_id: String,
    pub issue_code: String,
    pub title: String,
    pub description: String,
    pub branch: String,
    pub requested_by: String,
    pub agent_id: String,
    pub content_hash: String,
}

pub fn queued_for(conn: &Connection, room_id: &str, member_id: &str) -> Result<Vec<QueuedRun>, AppError> {
    let sql = "SELECT u.id, i.id, r.issue_prefix || '-' || i.seq_no, i.title, i.description, i.branch,
          u.requested_by, u.agent_id, u.note
        FROM team_issue_runs u JOIN team_issues i ON i.id = u.issue_id JOIN team_rooms r ON r.id = u.room_id
        JOIN team_agents a ON a.id = u.agent_id AND a.room_id = u.room_id
        WHERE u.room_id = ?1 AND u.status = 'queued' AND a.owner_member_id = ?2 ORDER BY u.rowid";
    let mut items = list(conn, sql, [room_id, member_id], |r| {
        Ok(QueuedRun {
            run_id: r.get(0)?, issue_id: r.get(1)?, issue_code: r.get(2)?, title: r.get(3)?,
            description: with_note(&r.get::<_, String>(4)?, &r.get::<_, String>(8)?), branch: r.get(5)?, requested_by: r.get(6)?, agent_id: r.get(7)?,
            content_hash: String::new(),
        })
    })?;
    for q in &mut items {
        q.content_hash = issue_content_hash(&q.title, &q.description, &q.branch);
    }
    Ok(items)
}

pub fn set_hash(conn: &Connection, id: &str, hash: &str, note: &str) -> Result<(), AppError> {
    conn.execute("UPDATE team_issue_runs SET content_hash = ?2, note = ?3 WHERE id = ?1", [id, hash, note]).map_err(err)?;
    Ok(())
}

/// Một câu UPDATE có điều kiện: hai máy cùng nhận thì chỉ một máy được.
pub fn claim(conn: &Connection, id: &str, hash: &str, now: i64) -> Result<(), AppError> {
    let sql = "UPDATE team_issue_runs SET status = 'running', started_at = ?2, lease_until = ?3, content_hash = ?4
               WHERE id = ?1 AND status = 'queued'";
    if conn.execute(sql, params![id, now, now + LEASE_SECS, hash]).map_err(err)? == 0 {
        return Err(AppError::Conflict("Phiên chạy đã có máy khác nhận hoặc không còn ở hàng đợi.".into()));
    }
    Ok(())
}

pub fn renew(conn: &Connection, id: &str, progress_json: &str, now: i64) -> Result<(), AppError> {
    let sql = "UPDATE team_issue_runs SET progress_json = ?2, lease_until = ?3 WHERE id = ?1 AND status = 'running'";
    conn.execute(sql, params![id, progress_json, now + LEASE_SECS]).map_err(err)?;
    Ok(())
}

/// Lượt `running` quá hạn lease thành `failed`, không tự chạy lại.
pub fn expire_stale_leases(conn: &Connection, now: i64) -> Result<Vec<(Run, Issue)>, AppError> {
    let sql = "SELECT room_id, id FROM team_issue_runs WHERE status = 'running' AND lease_until < ?1";
    let stale = list(conn, sql, [now], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = Vec::new();
    for (room, id) in stale {
        let mut run = runs::get(conn, &room, &id)?;
        run.status = "failed".into();
        run.error = "Hết thời hạn kết nối (lease expired).".into();
        run.finished_at = Some(now);
        runs::save(conn, &run)?;
        let issue = super::settle(conn, &run)?;
        out.push((run, issue));
    }
    Ok(out)
}
