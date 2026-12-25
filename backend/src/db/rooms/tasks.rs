//! Bảng việc kiểu 0.24.x: chỉ là hình chiếu của `team_issues`.
use super::work::{self, Issue};
use super::{err, list, Task};
use crate::error::AppError;
use rusqlite::{Connection, OptionalExtension, Row};

const SELECT: &str = "SELECT id, room_id, title, assignee_label,
    CASE status WHEN 'done' THEN 'done' WHEN 'in_progress' THEN 'doing' WHEN 'in_review' THEN 'doing' ELSE 'todo' END,
    branch, report_url, created_at, updated_at FROM team_issues";

fn row(r: &Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        id: r.get(0)?, room_id: r.get(1)?, title: r.get(2)?, assignee: r.get(3)?, status: r.get(4)?,
        branch: r.get(5)?, report_url: r.get(6)?, created_at: r.get(7)?, updated_at: r.get(8)?,
    })
}

pub fn of_issue(i: &Issue) -> Task {
    let status = match i.status.as_str() {
        "done" => "done",
        "in_progress" | "in_review" => "doing",
        _ => "todo",
    };
    Task {
        id: i.id.clone(), room_id: i.room_id.clone(), title: i.title.clone(),
        assignee: i.assignee_label.clone(), status: status.into(), branch: i.branch.clone(),
        report_url: i.report_url.clone(), created_at: i.created_at, updated_at: i.updated_at,
    }
}

/// Ghi việc cũ vào Issue; chỉ đổi trạng thái khi hình chiếu khác (giữ `backlog`, `in_review`).
pub fn upsert(conn: &Connection, t: &Task) -> Result<Issue, AppError> {
    let old = work::find(conn, &t.room_id, &t.id)?;
    let exists = old.is_some();
    let mut issue = old.unwrap_or_else(|| Issue::new(t.id.clone(), t.room_id.clone(), t.created_at));
    if !exists || of_issue(&issue).status != t.status {
        issue.status = match t.status.as_str() { "doing" => "in_progress", other => other }.into();
    }
    issue.title = t.title.clone();
    issue.assignee_label = t.assignee.clone();
    issue.branch = t.branch.clone();
    issue.report_url = t.report_url.clone();
    issue.updated_at = t.updated_at;
    if exists { work::update(conn, &issue)?; } else { work::insert(conn, &mut issue)?; }
    Ok(issue)
}

pub fn get(conn: &Connection, room_id: &str, id: &str) -> Result<Task, AppError> {
    let sql = format!("{SELECT} WHERE room_id = ?1 AND id = ?2");
    conn.query_row(&sql, [room_id, id], row)
        .optional()
        .map_err(err)?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy việc trong phòng này.".into()))
}

pub fn list_for(conn: &Connection, room_id: &str) -> Result<Vec<Task>, AppError> {
    let sql = format!("{SELECT} WHERE room_id = ?1 ORDER BY created_at, seq_no");
    list(conn, &sql, [room_id], row)
}
