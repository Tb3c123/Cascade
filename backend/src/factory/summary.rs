//! Tóm tắt dây chuyền mới nhất của mỗi thẻ Kanboard.
use super::db_err;
use crate::error::AppError;
use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};

/// Map `task_id` (chuỗi) → phiên factory mới nhất trong các Thread gắn thẻ đó.
pub fn latest_by_task(conn: &Connection, project_id: i64) -> Result<Value, AppError> {
    // Xếp cũ trước mới sau: phiên mới ghi đè phiên cũ cùng thẻ.
    let mut stmt = conn.prepare(
        "SELECT t.kanboard_task_id, s.id, s.title, s.status, s.gate, s.max_rounds,
           (SELECT COALESCE(MAX(p.round_no), 1) FROM crew_steps p WHERE p.session_id = s.id),
           (SELECT COUNT(*) FROM crew_steps p WHERE p.session_id = s.id AND p.status = 'running')
         FROM crew_sessions s JOIN threads t ON t.id = s.thread_id
         WHERE s.mode = 'factory' AND t.kanboard_project_id = ?1 AND t.kanboard_task_id IS NOT NULL
         ORDER BY s.created_at, s.rowid",
    ).map_err(db_err)?;
    let rows = stmt.query_map(params![project_id], |r| {
        let (mut status, mut gate): (String, Option<String>) = (r.get(3)?, r.get(4)?);
        // Cùng quy tắc với ảnh chụp của Dock.
        if matches!(status.as_str(), "done" | "cancelled") {
            gate = None;
        } else if status == "active" && gate.is_some() {
            status = "waiting_po".into();
        }
        Ok((r.get::<_, i64>(0)?, json!({
            "session_id": r.get::<_, String>(1)?, "title": r.get::<_, String>(2)?, "status": status, "gate": gate,
            "max_rounds": r.get::<_, i64>(5)?, "round": r.get::<_, i64>(6)?.max(1), "running_count": r.get::<_, i64>(7)?,
        })))
    }).map_err(db_err)?;
    let mut map = Map::new();
    for row in rows {
        let (task_id, summary) = row.map_err(db_err)?;
        map.insert(task_id.to_string(), summary);
    }
    Ok(Value::Object(map))
}
