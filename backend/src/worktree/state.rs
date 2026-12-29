//! Trạng thái chuẩn bị worktree (`preparing → ready | failed`), tin chờ gửi và khóa theo kho.
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

const COLUMNS: &[(&str, &str)] = &[
    ("state", "TEXT NOT NULL DEFAULT 'ready'"), ("step", "TEXT NOT NULL DEFAULT ''"),
    ("error", "TEXT NOT NULL DEFAULT ''"), ("attempt", "INTEGER NOT NULL DEFAULT 1"),
    ("base_sha", "TEXT NOT NULL DEFAULT ''"), ("pending_json", "TEXT NOT NULL DEFAULT ''"),
];

/// Mọi thao tác tạo, gộp, gỡ trên cùng một kho phải cầm khóa này (không lồng nhau).
pub fn repo_lock(repo: &Path) -> Arc<Mutex<()>> {
    static LOCKS: LazyLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = LazyLock::new(Default::default);
    let dir = super::git::git_dir(repo).unwrap_or_else(|| repo.to_path_buf());
    let key = std::fs::canonicalize(&dir).unwrap_or(dir);
    LOCKS.lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_default().clone()
}

fn err(e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("worktree state: {e}"))
}

pub fn migrate(conn: &Connection) -> Result<(), AppError> {
    for (name, def) in COLUMNS {
        let sql = "SELECT COUNT(*) FROM pragma_table_info('thread_worktrees') WHERE name = ?1";
        if conn.query_row(sql, [name], |r| r.get::<_, i64>(0)).map_err(err)? == 0 {
            conn.execute_batch(&format!("ALTER TABLE thread_worktrees ADD COLUMN {name} {def}")).map_err(err)?;
        }
    }
    Ok(())
}

#[derive(serde::Serialize)]
pub struct Status {
    pub state: String,
    pub step: String,
    pub error: String,
    pub attempt: i64,
    pub has_pending: bool,
    pub branch: String,
    pub base_ref: String,
}

pub fn status(conn: &Connection, id: &str) -> Result<Option<Status>, AppError> {
    let sql = "SELECT state, step, error, attempt, pending_json <> '', branch, base_ref FROM thread_worktrees WHERE thread_id = ?1";
    conn.query_row(sql, [id], |r| Ok(Status {
        state: r.get(0)?, step: r.get(1)?, error: r.get(2)?, attempt: r.get(3)?,
        has_pending: r.get(4)?, branch: r.get(5)?, base_ref: r.get(6)?,
    })).optional().map_err(err)
}

pub fn all_states(conn: &Connection) -> Result<HashMap<String, String>, AppError> {
    let mut stmt = conn.prepare("SELECT thread_id, state FROM thread_worktrees").map_err(err)?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Chat không có worktree hoặc worktree đã sẵn sàng thì cho qua.
pub fn ensure_ready(conn: &Connection, id: &str) -> Result<(), AppError> {
    match status(conn, id)? {
        Some(s) if s.state == "preparing" => Err(AppError::Conflict("Nhánh riêng đang được chuẩn bị, đợi một chút.".into())),
        Some(s) if s.state == "failed" => Err(AppError::Conflict(format!("Tạo nhánh riêng thất bại: {} Hãy bấm Thử lại.", s.error))),
        _ => Ok(()),
    }
}

pub fn ensure_none_preparing(conn: &Connection, ws_id: &str) -> Result<(), AppError> {
    let sql = "SELECT COUNT(*) FROM thread_worktrees w JOIN threads t ON t.id = w.thread_id
         WHERE LOWER(t.workspace_id) = LOWER(?1) AND w.state = 'preparing'";
    if conn.query_row(sql, [ws_id], |r| r.get::<_, i64>(0)).map_err(err)? > 0 {
        return Err(AppError::Conflict("Project còn nhánh riêng đang được tạo, đợi xong rồi xoá.".into()));
    }
    Ok(())
}

/// Số dòng bằng 0: chat đã bị xóa hoặc lần thử này không còn hiệu lực. `error = None` là thành công.
pub fn finish(conn: &Connection, id: &str, attempt: i64, error: Option<&str>) -> Result<usize, AppError> {
    let sql = "UPDATE thread_worktrees SET state = IIF(?3 IS NULL, 'ready', 'failed'), step = IIF(?3 IS NULL, 'ready', step),
         error = COALESCE(?3, '') WHERE thread_id = ?1 AND state = 'preparing' AND attempt = ?2";
    conn.execute(sql, params![id, attempt, error]).map_err(err)
}

pub fn set_step(conn: &Connection, id: &str, attempt: i64, step: &str) -> Result<(), AppError> {
    let sql = "UPDATE thread_worktrees SET step = ?3 WHERE thread_id = ?1 AND state = 'preparing' AND attempt = ?2";
    conn.execute(sql, params![id, attempt, step]).map(|_| ()).map_err(err)
}

/// `true`: đã giữ tin làm tin chờ. `false`: không ở trạng thái `preparing`, gửi như thường.
pub fn queue(conn: &Connection, id: &str, json: &str) -> Result<bool, AppError> {
    let sql = "UPDATE thread_worktrees SET pending_json = ?2 WHERE thread_id = ?1 AND state = 'preparing' AND pending_json = ''";
    if conn.execute(sql, params![id, json]).map_err(err)? > 0 {
        return Ok(true);
    }
    if status(conn, id)?.is_some_and(|s| s.state == "preparing") {
        return Err(AppError::Conflict("Đã có một tin đang chờ nhánh riêng, hãy đợi.".into()));
    }
    Ok(false)
}

pub fn pending(conn: &Connection, id: &str) -> Result<Option<String>, AppError> {
    let sql = "SELECT pending_json FROM thread_worktrees WHERE thread_id = ?1 AND state = 'ready' AND pending_json <> ''";
    conn.query_row(sql, [id], |r| r.get(0)).optional().map_err(err)
}

pub fn clear_pending(conn: &Connection, id: &str) -> Result<(), AppError> {
    let sql = "UPDATE thread_worktrees SET pending_json = '', error = '' WHERE thread_id = ?1 AND pending_json <> ''";
    conn.execute(sql, [id]).map(|_| ()).map_err(err)
}

pub fn note_send_error(conn: &Connection, id: &str, why: &str) -> Result<(), AppError> {
    let sql = "UPDATE thread_worktrees SET error = ?2 WHERE thread_id = ?1 AND state = 'ready' AND pending_json <> ''";
    conn.execute(sql, params![id, why]).map(|_| ()).map_err(err)
}

/// Lúc khởi động: job nền đã chết theo tiến trình cũ. Giữ tin chờ, không tự gửi.
pub fn fail_interrupted(conn: &Connection) -> Result<usize, AppError> {
    let sql = "UPDATE thread_worktrees SET state = 'failed', error = 'Máy chủ vừa khởi động lại trong lúc tạo nhánh riêng.'
         WHERE state = 'preparing'";
    conn.execute(sql, []).map_err(err)
}
