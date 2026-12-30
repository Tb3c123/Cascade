//! Đội hình vai đang bật của workspace: chụp lúc PO duyệt và trả cho Lead khỏi đoán tên vai.
use super::db_err;
use crate::config::AppConfig;
use crate::db::thread_repo;
use crate::error::AppError;
use crate::orchestrator::settings::load_settings;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::Path;

/// Cùng cách suy mã dự án như lúc giao việc: mã workspace, không có thì tên thư mục.
fn workspace(conn: &Connection, thread_id: &str) -> Result<String, AppError> {
    let Some(t) = thread_repo::get_thread(conn, thread_id)? else { return Ok(String::new()) };
    let from_path = || t.workspace_path.as_deref().and_then(|p| Path::new(p).file_name())
        .map(|n| n.to_string_lossy().to_lowercase());
    Ok(t.workspace_id.clone().filter(|w| !w.is_empty()).or_else(from_path).unwrap_or_default())
}

fn current(conn: &Connection, cfg: &AppConfig, thread_id: &str) -> Result<Value, AppError> {
    let routes = load_settings(conn)?.role_routes;
    let roles = crate::roles::list(cfg, &workspace(conn, thread_id)?, &routes);
    Ok(roles.into_iter().filter(|r| r.def.enabled).map(|r| json!({
        "id": r.id, "name": r.def.name, "stage": r.def.stage, "permission": r.def.permission,
        "cli": r.def.cli, "tier": r.def.tier, "skills": r.def.skills,
    })).collect::<Vec<_>>().into())
}

pub fn capture(conn: &Connection, cfg: &AppConfig, session_id: &str, thread_id: &str) -> Result<(), AppError> {
    let crew = current(conn, cfg, thread_id)?.to_string();
    conn.execute("UPDATE crew_sessions SET crew_json = ?2 WHERE id = ?1", params![session_id, crew])
        .map(|_| ()).map_err(db_err)
}

/// Bản chụp của phiên; chưa duyệt thì đọc `roles.json` hiện tại.
pub fn roles_of(conn: &Connection, cfg: &AppConfig, session_id: &str, thread_id: &str) -> Result<Value, AppError> {
    let saved: Option<String> = conn.query_row("SELECT crew_json FROM crew_sessions WHERE id = ?1",
        params![session_id], |r| r.get(0)).optional().map_err(db_err)?.flatten();
    match saved.and_then(|raw| serde_json::from_str(&raw).ok()) {
        Some(v) => Ok(v),
        None => current(conn, cfg, thread_id),
    }
}
