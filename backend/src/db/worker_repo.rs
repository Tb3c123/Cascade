//! Persist or patch `[CASCADE_WORKERS]` metadata on an existing assistant message.

use crate::db::worker_cleanup::format_workers_block;
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

pub fn upsert_message_worker(conn: &Connection, msg_id: &str, worker: &Value) -> Result<(), AppError> {
    let Some(content): Option<String> = conn
        .query_row("SELECT content FROM messages WHERE id = ?1", params![msg_id], |r| r.get(0))
        .optional()
        .map_err(|e| AppError::Internal(format!("read msg worker: {e}")))?
    else {
        return Ok(());
    };
    let wid = worker.get("worker_id").and_then(Value::as_str).unwrap_or("");
    let (base, mut list) = split_workers(&content);
    if let Some(slot) = list.iter_mut().find(|w| w.get("worker_id").and_then(Value::as_str) == Some(wid)) {
        *slot = worker.clone();
    } else {
        list.push(worker.clone());
    }
    let updated = format!("{base}\n{}", format_workers_block(&list));
    conn.execute("UPDATE messages SET content = ?2 WHERE id = ?1", params![msg_id, updated])
        .map_err(|e| AppError::Internal(format!("update msg worker: {e}")))?;
    Ok(())
}

fn split_workers(content: &str) -> (String, Vec<Value>) {
    let (start_tag, end_tag) = ("[CASCADE_WORKERS]", "[/CASCADE_WORKERS]");
    let Some(s) = content.find(start_tag) else {
        return (content.trim_end().to_string(), Vec::new());
    };
    let rest = &content[s + start_tag.len()..];
    let Some(e) = rest.find(end_tag) else {
        return (content.trim_end().to_string(), Vec::new());
    };
    let parsed = serde_json::from_str::<Vec<Value>>(&rest[..e]).unwrap_or_default();
    let base = format!("{}{}", content[..s].trim_end(), rest[e + end_tag.len()..].trim_end());
    (base, parsed)
}

/// Tên vai trò mà bộ giao việc hay dùng → tên Cascade lưu.
pub fn canonical_role(role: &str) -> String {
    let key = role.trim().to_lowercase();
    match key.as_str() {
        "lead" => "dev-pm-lead",
        "main" => "director",
        "media" => "dept-media",
        "nasops" | "nas-ops" | "dept-nasops" => "dept-nas-ops",
        _ => return key,
    }.into()
}

/// Latest thread in `workspace_id` whose `agent_role` matches `role` (case-insensitive, aliases allowed), excluding
/// the caller thread. Bỏ qua chat đã cất kho. Chat đã được tiếp nối sang chat cùng vai trò thì xếp sau chat tiếp nối.
pub fn find_thread_by_workspace_role(
    conn: &Connection,
    workspace_id: &str,
    role: &str,
    exclude_thread_id: &str,
) -> Result<Option<crate::db::thread_repo::ThreadRow>, AppError> {
    let id: Option<String> = conn
        .query_row(
            "SELECT id FROM threads
             WHERE LOWER(COALESCE(workspace_id, '')) = LOWER(?1) AND LOWER(agent_role) IN (LOWER(?2), ?4) AND id != ?3 AND archived_at IS NULL
             ORDER BY EXISTS (SELECT 1 FROM threads c WHERE c.parent_thread_id = threads.id AND c.id != ?3
               AND c.archived_at IS NULL AND LOWER(c.agent_role) = LOWER(threads.agent_role)), updated_at DESC LIMIT 1",
            params![workspace_id, role.trim(), exclude_thread_id, canonical_role(role)],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| AppError::Internal(format!("find thread by role: {e}")))?;
    match id {
        Some(id) => crate::db::thread_repo::get_thread(conn, &id),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(conn: &Connection, id: &str, ws: &str, role: &str, updated: i64) {
        conn.execute(
            "INSERT INTO threads (id, title, workspace_id, agent_role, created_at, updated_at) VALUES (?1, ?1, ?2, ?3, 0, ?4)",
            params![id, ws, role, updated],
        )
        .unwrap();
    }

    #[test]
    fn finds_latest_matching_thread_excluding_caller() {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::schema::init_schema(&conn).unwrap();
        add(&conn, "t_old", "Cascade", "dev-backend", 1);
        add(&conn, "t_new", "cascade", "DEV-BACKEND", 5);
        add(&conn, "t_other", "cascade", "dev-frontend", 9);
        let hit = find_thread_by_workspace_role(&conn, "CASCADE", "dev-backend", "t_caller").unwrap();
        assert_eq!(hit.map(|t| t.id).as_deref(), Some("t_new"));
        let hit = find_thread_by_workspace_role(&conn, "cascade", "dev-backend", "t_new").unwrap();
        assert_eq!(hit.map(|t| t.id).as_deref(), Some("t_old"));
        add(&conn, "t_lead", "cascade", "dev-pm-lead", 3);
        let hit = find_thread_by_workspace_role(&conn, "cascade", "Lead", "").unwrap();
        assert_eq!(hit.map(|t| t.id).as_deref(), Some("t_lead"), "tên tắt của vai trò");
        add(&conn, "t_next", "cascade", "dev-pm-lead", 2);
        conn.execute("UPDATE threads SET parent_thread_id = 't_lead' WHERE id = 't_next'", []).unwrap();
        let hit = find_thread_by_workspace_role(&conn, "cascade", "lead", "").unwrap();
        assert_eq!(hit.map(|t| t.id).as_deref(), Some("t_next"), "chat tiếp nối thắng dù chat cũ mới hơn");
        assert!(find_thread_by_workspace_role(&conn, "other", "dev-backend", "x").unwrap().is_none());
    }
}
