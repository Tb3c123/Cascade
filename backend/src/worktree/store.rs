//! Bảng `thread_worktrees`: worktree của từng chat. Xóa thread thì dòng tự xóa (ON DELETE CASCADE),
//! nên bên gọi phải đọc thông tin worktree trước khi xóa thread.
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};

#[derive(Clone, Debug)]
pub struct Worktree {
    pub thread_id: String,
    pub repo_path: String,
    pub path: String,
    pub branch: String,
    pub base_ref: String,
}

fn err(ctx: &str) -> impl Fn(rusqlite::Error) -> AppError + '_ {
    move |e| AppError::Internal(format!("{ctx}: {e}"))
}

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS thread_worktrees (
           thread_id TEXT PRIMARY KEY REFERENCES threads(id) ON DELETE CASCADE,
           repo_path TEXT NOT NULL, path TEXT NOT NULL, branch TEXT NOT NULL,
           base_ref TEXT NOT NULL, created_at INTEGER NOT NULL);",
    )
    .map_err(err("init thread_worktrees"))?;
    super::state::migrate(conn)
}

/// Dòng cho job tạo nền; `insert` thường dùng mặc định `ready`.
pub fn insert_preparing(conn: &Connection, w: &Worktree, base_sha: &str, now: i64) -> Result<(), AppError> {
    insert(conn, w, now)?;
    conn.execute("UPDATE thread_worktrees SET state = 'preparing', step = 'branch', base_sha = ?2 WHERE thread_id = ?1",
        params![w.thread_id, base_sha]).map(|_| ()).map_err(err("insert preparing"))
}

/// Chuyển `failed → preparing` một lần duy nhất; trả `(lần thử mới, base_sha)`.
pub fn claim_retry(conn: &Connection, thread_id: &str) -> Result<Option<(i64, String)>, AppError> {
    conn.query_row(
        "UPDATE thread_worktrees SET state = 'preparing', step = 'branch', error = '', attempt = attempt + 1
         WHERE thread_id = ?1 AND state = 'failed' RETURNING attempt, base_sha",
        [thread_id], |r| Ok((r.get(0)?, r.get(1)?)),
    ).optional().map_err(err("retry worktree"))
}

pub fn insert(conn: &Connection, w: &Worktree, now: i64) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO thread_worktrees (thread_id, repo_path, path, branch, base_ref, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![w.thread_id, w.repo_path, w.path, w.branch, w.base_ref, now],
    )
    .map(|_| ())
    .map_err(err("insert worktree"))
}

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Worktree> {
    Ok(Worktree { thread_id: r.get(0)?, repo_path: r.get(1)?, path: r.get(2)?, branch: r.get(3)?, base_ref: r.get(4)? })
}

const COLS: &str = "w.thread_id, w.repo_path, w.path, w.branch, w.base_ref";

pub fn get(conn: &Connection, thread_id: &str) -> Result<Option<Worktree>, AppError> {
    conn.query_row(&format!("SELECT {COLS} FROM thread_worktrees w WHERE w.thread_id = ?1"), [thread_id], row)
        .optional()
        .map_err(err("get worktree"))
}

pub fn by_workspace(conn: &Connection, ws_id: &str) -> Result<Vec<Worktree>, AppError> {
    let sql = format!(
        "SELECT {COLS} FROM thread_worktrees w JOIN threads t ON t.id = w.thread_id WHERE LOWER(t.workspace_id) = LOWER(?1)"
    );
    let mut stmt = conn.prepare(&sql).map_err(err("prepare worktrees"))?;
    let rows = stmt.query_map([ws_id], row).map_err(err("query worktrees"))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err("collect worktrees"))
}

/// Chuyển worktree sang chat tiếp nối (wrap-up).
pub fn transfer(conn: &Connection, from: &str, to: &str) -> Result<(), AppError> {
    conn.execute("UPDATE thread_worktrees SET thread_id = ?2 WHERE thread_id = ?1", params![from, to])
        .map(|_| ())
        .map_err(err("transfer worktree"))
}
