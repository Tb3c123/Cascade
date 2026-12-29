//! Vòng đời phiên gốc do chính Cascade mở mới. Không có dòng = đóng băng, không bao giờ tự dọn.
use crate::auth::unix_now;
use crate::error::AppError;
use rusqlite::{params, Connection};
use std::collections::HashMap;

pub struct Lifecycle {
    pub thread_id: Option<String>,
    pub kind: String,
    pub last_used_at: i64,
    /// `active` | `deleting` | `deleted`.
    pub state: String,
    /// `None` = chat không gắn Issue; `Some(None)` = Issue chưa Done; `Some(Some(t))` = Done từ `t`.
    pub issue_done: Option<Option<i64>>,
}

fn map_err(e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("lifecycle: {e}"))
}

/// Chỉ gọi cho phiên CLI vừa mở mới (lượt không kèm mã cũ). `kind` rỗng thì lấy theo thread.
pub fn record_new(conn: &Connection, cli: &str, native_id: &str, thread_id: &str, kind: Option<&str>) -> Result<(), AppError> {
    conn.execute(
        "INSERT OR IGNORE INTO native_session_lifecycle (cli, native_id, thread_id, kind, spawned_at, last_used_at)
         VALUES (?1, ?2, ?3, COALESCE(?4, (SELECT kind FROM threads WHERE id = ?3), 'personal'), ?5, ?5)",
        params![cli, native_id, thread_id, kind, unix_now()],
    ).map_err(map_err)?;
    Ok(())
}

/// Lượt mới trên phiên đang gắn: dời mốc dùng gần nhất. Phiên đóng băng không có dòng nên không đổi.
pub fn touch(conn: &Connection, thread_id: &str, cli: &str) -> Result<(), AppError> {
    conn.execute(
        "UPDATE native_session_lifecycle SET last_used_at = ?3 WHERE cli = ?2 AND native_id IN
           (SELECT native_id FROM thread_cli_sessions WHERE thread_id = ?1 AND cli = ?2)",
        params![thread_id, cli, unix_now()],
    ).map_err(map_err)?;
    Ok(())
}

/// Người dùng gắn tay hoặc bên ngoài báo phiên: từ đó không tự dọn nữa.
pub fn freeze(conn: &Connection, cli: &str, native_id: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM native_session_lifecycle WHERE cli = ?1 AND native_id = ?2", params![cli, native_id])
        .map_err(map_err)?;
    Ok(())
}

/// Xóa chat nhưng chọn giữ phiên gốc.
pub fn freeze_thread(conn: &Connection, thread_id: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM native_session_lifecycle WHERE thread_id = ?1", [thread_id]).map_err(map_err)?;
    Ok(())
}

pub fn all(conn: &Connection) -> Result<HashMap<(String, String), Lifecycle>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT l.cli, l.native_id, l.thread_id, l.kind, l.last_used_at, l.state, i.thread_id IS NOT NULL, i.done_at
             FROM native_session_lifecycle l LEFT JOIN team_issue_threads i ON i.thread_id = l.thread_id",
        )
        .map_err(map_err)?;
    let rows = stmt.query_map([], |r| {
        let done_at: Option<i64> = r.get(7)?;
        let issue_done = r.get::<_, bool>(6)?.then_some(done_at);
        Ok(((r.get(0)?, r.get(1)?), Lifecycle { thread_id: r.get(2)?, kind: r.get(3)?, last_used_at: r.get(4)?, state: r.get(5)?, issue_done }))
    }).map_err(map_err)?;
    rows.collect::<Result<_, _>>().map_err(map_err)
}

pub fn set_state(conn: &Connection, cli: &str, native_id: &str, state: &str) -> Result<(), AppError> {
    conn.execute("UPDATE native_session_lifecycle SET state = ?3 WHERE cli = ?1 AND native_id = ?2", params![cli, native_id, state])
        .map_err(map_err)?;
    Ok(())
}
