//! Hộp việc cần xử lý, tổng hợp từ Issue `in_review` và lượt chạy đang chờ hoặc lỗi.
use super::super::list;
use crate::error::AppError;
use rusqlite::{Connection, Row};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct InboxItem {
    pub id: String,
    /// `in_review`, `run_queued` hoặc `run_failed`.
    pub kind: String,
    pub issue_id: String,
    pub issue_code: String,
    pub issue_title: String,
    pub run_id: String,
    pub agent_id: String,
    pub summary: String,
    pub updated_at: i64,
}

// Lượt lỗi chỉ tính khi là lượt mới nhất của Issue chưa xong, để lỗi cũ không tích lại.
const SQL: &str = "
SELECT i.id, 'in_review', i.id, r.issue_prefix || '-' || i.seq_no, i.title, '', i.assignee_agent_id, '', i.updated_at
  FROM team_issues i JOIN team_rooms r ON r.id = i.room_id
  WHERE i.room_id = ?1 AND i.status = 'in_review'
UNION ALL
SELECT u.id, 'run_' || u.status, i.id, r.issue_prefix || '-' || i.seq_no, i.title, u.id, u.agent_id, u.error,
       COALESCE(u.finished_at, u.created_at)
  FROM team_issue_runs u JOIN team_issues i ON i.id = u.issue_id JOIN team_rooms r ON r.id = u.room_id
  WHERE u.room_id = ?1 AND (u.status = 'queued' OR (u.status = 'failed' AND i.status <> 'done'
    AND u.rowid = (SELECT MAX(rowid) FROM team_issue_runs x WHERE x.issue_id = u.issue_id)))
ORDER BY 9 DESC";

fn row(r: &Row<'_>) -> rusqlite::Result<InboxItem> {
    Ok(InboxItem {
        id: r.get(0)?, kind: r.get(1)?, issue_id: r.get(2)?, issue_code: r.get(3)?, issue_title: r.get(4)?,
        run_id: r.get(5)?, agent_id: r.get(6)?, summary: r.get(7)?, updated_at: r.get(8)?,
    })
}

pub fn items(conn: &Connection, room_id: &str) -> Result<Vec<InboxItem>, AppError> {
    list(conn, SQL, [room_id], row)
}
