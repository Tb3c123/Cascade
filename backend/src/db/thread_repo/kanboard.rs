//! Truy vấn thread đã gắn với thẻ Kanboard.

use super::{map_err, row_to_thread, ThreadRow, SELECT_THREAD};
use crate::error::AppError;
use rusqlite::{params, Connection};

/// Thread gắn thẻ thuộc một project Kanboard, mới cập nhật đứng trước.
pub fn list_by_kanboard_project(conn: &Connection, project_id: i64) -> Result<Vec<ThreadRow>, AppError> {
    let mut stmt = conn
        .prepare(&format!(
            "{SELECT_THREAD}
             WHERE kanboard_project_id = ?1 AND kanboard_task_id IS NOT NULL
             ORDER BY updated_at DESC, id DESC"
        ))
        .map_err(|e| map_err("prepare list_by_kanboard_project", e))?;
    let rows = stmt
        .query_map(params![project_id], row_to_thread)
        .map_err(|e| map_err("query list_by_kanboard_project", e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| map_err("collect list_by_kanboard_project", e))
}
