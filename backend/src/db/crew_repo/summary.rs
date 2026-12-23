//! Tóm tắt phiên Bàn tròn mới nhất của mỗi thẻ Kanboard.
use super::db_err;
use crate::error::AppError;
use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};

/// Map `task_id` (chuỗi) → phiên mới nhất trong các Thread gắn thẻ đó.
pub fn latest_by_task(conn: &Connection, project_id: i64) -> Result<Value, AppError> {
    // Xếp cũ trước mới sau: phiên mới ghi đè phiên cũ cùng thẻ.
    let mut stmt = conn.prepare(
        "SELECT t.kanboard_task_id, s.id, s.status, s.title,
           (SELECT COUNT(*) FROM crew_members m WHERE m.session_id = s.id AND m.state = 'working'),
           (SELECT COUNT(*) FROM crew_members m WHERE m.session_id = s.id)
         FROM crew_sessions s JOIN threads t ON t.id = s.thread_id
         WHERE t.kanboard_project_id = ?1 AND t.kanboard_task_id IS NOT NULL
         ORDER BY s.created_at, s.rowid",
    ).map_err(db_err)?;
    let rows = stmt.query_map(params![project_id], |r| {
        Ok((r.get::<_, i64>(0)?, json!({
            "session_id": r.get::<_, String>(1)?, "status": r.get::<_, String>(2)?,
            "title": r.get::<_, String>(3)?, "working_count": r.get::<_, i64>(4)?,
            "member_count": r.get::<_, i64>(5)?,
        })))
    }).map_err(db_err)?;
    let mut map = Map::new();
    for row in rows {
        let (task_id, summary) = row.map_err(db_err)?;
        map.insert(task_id.to_string(), summary);
    }
    Ok(Value::Object(map))
}
