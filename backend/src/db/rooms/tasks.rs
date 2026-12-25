//! Bảng việc chung của phòng.
use super::{err, list, Task};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};

const COLS: &str = "id, room_id, title, assignee, status, branch, report_url, created_at, updated_at";

fn row(r: &Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        id: r.get(0)?, room_id: r.get(1)?, title: r.get(2)?, assignee: r.get(3)?, status: r.get(4)?,
        branch: r.get(5)?, report_url: r.get(6)?, created_at: r.get(7)?, updated_at: r.get(8)?,
    })
}

pub fn upsert(conn: &Connection, t: &Task) -> Result<(), AppError> {
    conn.execute(
        &format!(
            "INSERT INTO team_tasks ({COLS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
             ON CONFLICT(id) DO UPDATE SET title = ?3, assignee = ?4, status = ?5, branch = ?6,
             report_url = ?7, updated_at = ?9"
        ),
        params![t.id, t.room_id, t.title, t.assignee, t.status, t.branch, t.report_url,
            t.created_at, t.updated_at],
    )
    .map_err(err)?;
    Ok(())
}

pub fn get(conn: &Connection, room_id: &str, id: &str) -> Result<Task, AppError> {
    let sql = format!("SELECT {COLS} FROM team_tasks WHERE room_id = ?1 AND id = ?2");
    conn.query_row(&sql, [room_id, id], row)
        .optional()
        .map_err(err)?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy việc trong phòng này.".into()))
}

pub fn list_for(conn: &Connection, room_id: &str) -> Result<Vec<Task>, AppError> {
    let sql = format!("SELECT {COLS} FROM team_tasks WHERE room_id = ?1 ORDER BY created_at, rowid");
    list(conn, &sql, [room_id], row)
}
