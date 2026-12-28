//! Lượt Agent chạy cho một Issue.
use super::super::{err, list};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Run {
    pub id: String,
    pub issue_id: String,
    pub room_id: String,
    pub agent_id: String,
    pub requested_by: String,
    pub status: String,
    pub lease_until: Option<i64>,
    pub cancel_requested: bool,
    pub progress_json: String,
    pub summary: String,
    pub branch: String,
    pub artifact_id: String,
    pub error: String,
    pub thread_id: String,
    pub run_id: String,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

const COLS: &str = "id, issue_id, room_id, agent_id, requested_by, status, lease_until, cancel_requested,
    progress_json, summary, branch, artifact_id, error, thread_id, run_id, created_at, started_at, finished_at";

fn row(r: &Row<'_>) -> rusqlite::Result<Run> {
    Ok(Run {
        id: r.get(0)?, issue_id: r.get(1)?, room_id: r.get(2)?, agent_id: r.get(3)?,
        requested_by: r.get(4)?, status: r.get(5)?, lease_until: r.get(6)?, cancel_requested: r.get(7)?,
        progress_json: r.get(8)?, summary: r.get(9)?, branch: r.get(10)?, artifact_id: r.get(11)?,
        error: r.get(12)?, thread_id: r.get(13)?, run_id: r.get(14)?, created_at: r.get(15)?,
        started_at: r.get(16)?, finished_at: r.get(17)?,
    })
}

/// Ghi lượt mới; mỗi Issue chỉ có một lượt đang chờ hoặc đang chạy.
pub fn insert_exclusive(conn: &Connection, r: &Run) -> Result<(), AppError> {
    let n = conn
        .execute(
            "INSERT INTO team_issue_runs (id, issue_id, room_id, agent_id, requested_by, status, created_at, started_at)
             SELECT ?1,?2,?3,?4,?5,?6,?7,?8 WHERE NOT EXISTS
               (SELECT 1 FROM team_issue_runs WHERE issue_id = ?2 AND status IN ('queued','running'))",
            params![r.id, r.issue_id, r.room_id, r.agent_id, r.requested_by, r.status, r.created_at, r.started_at],
        )
        .map_err(err)?;
    if n == 0 {
        return Err(AppError::Conflict("Issue này đang có một lượt chạy.".into()));
    }
    Ok(())
}

/// Issue đang có lượt chờ hoặc đang chạy.
pub fn has_active(conn: &Connection, issue_id: &str) -> Result<bool, AppError> {
    let sql = "SELECT EXISTS(SELECT 1 FROM team_issue_runs WHERE issue_id = ?1 AND status IN ('queued','running'))";
    conn.query_row(sql, [issue_id], |r| r.get(0)).map_err(err)
}

/// Lưu phần thay đổi trong lúc chạy; `cancel_requested` chỉ đổi qua `request_cancel`.
pub fn save(conn: &Connection, r: &Run) -> Result<(), AppError> {
    conn.execute(
        "UPDATE team_issue_runs SET status = ?2, progress_json = ?3, summary = ?4, branch = ?5,
           artifact_id = ?6, error = ?7, thread_id = ?8, run_id = ?9, finished_at = ?10 WHERE id = ?1",
        params![r.id, r.status, r.progress_json, r.summary, r.branch, r.artifact_id, r.error,
            r.thread_id, r.run_id, r.finished_at],
    )
    .map_err(err)?;
    Ok(())
}

pub fn get(conn: &Connection, room_id: &str, id: &str) -> Result<Run, AppError> {
    let sql = format!("SELECT {COLS} FROM team_issue_runs WHERE room_id = ?1 AND id = ?2");
    conn.query_row(&sql, [room_id, id], row)
        .optional()
        .map_err(err)?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy lượt chạy.".into()))
}

/// Các lượt mới nhất của phòng, mới trước.
pub fn recent(conn: &Connection, room_id: &str, limit: i64) -> Result<Vec<Run>, AppError> {
    let sql = format!("SELECT {COLS} FROM team_issue_runs WHERE room_id = ?1 ORDER BY rowid DESC LIMIT ?2");
    list(conn, &sql, params![room_id, limit], row)
}

pub fn request_cancel(conn: &Connection, id: &str) -> Result<(), AppError> {
    // Lượt còn ở hàng đợi thì hủy hẳn, không để máy khác nhận sau đó.
    let sql = "UPDATE team_issue_runs SET cancel_requested = 1,
        status = CASE status WHEN 'queued' THEN 'cancelled' ELSE status END,
        finished_at = CASE status WHEN 'queued' THEN CAST(strftime('%s','now') AS INTEGER) ELSE finished_at END
        WHERE id = ?1 AND status IN ('queued','running')";
    conn.execute(sql, [id]).map_err(err)?;
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM team_issue_runs WHERE id = ?1", [id]).map_err(err)?;
    Ok(())
}

/// Khởi động lại Host: lượt chạy tại chỗ (không lease) coi như lỗi. Lượt của máy khác giữ nguyên, lease tự xử.
pub fn fail_interrupted(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "UPDATE team_issues SET status = 'todo' WHERE status = 'in_progress' AND id IN
           (SELECT issue_id FROM team_issue_runs WHERE status = 'running' AND lease_until IS NULL);
         UPDATE team_issue_runs SET status = 'failed', error = 'Bị ngắt do máy chủ khởi động lại.',
           finished_at = CAST(strftime('%s','now') AS INTEGER) WHERE status = 'running' AND lease_until IS NULL;",
    )
    .map_err(err)
}
