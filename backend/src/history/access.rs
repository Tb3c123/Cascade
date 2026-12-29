//! Phạm vi một chat được đọc. Dự án luôn lấy từ DB theo `thread_id`, không nhận từ nơi gọi.
use super::db_err;
use crate::error::AppError;
use rusqlite::{Connection, OptionalExtension};

/// Điều kiện cho bảng `threads t`, dùng hai tham số `:me` và `:ws`.
/// Chat của lượt chạy từ máy khác không bao giờ hiện ra ở chat khác.
pub const VISIBLE: &str = "(t.id = :me OR (:ws <> '' AND t.workspace_id = :ws AND t.is_remote_run = 0))";

pub struct Reach {
    pub thread_id: String,
    /// Rỗng = chỉ chính chat này.
    pub workspace: String,
}

/// Chat không thuộc dự án nào (`NULL` hoặc rỗng) và chat từ máy khác chỉ thấy chính nó.
/// `__root__` là một giá trị như mọi dự án khác nên không lẫn với `NULL`.
pub fn reach(conn: &Connection, thread_id: &str, whole_project: bool) -> Result<Reach, AppError> {
    let row: Option<(Option<String>, bool)> = conn
        .query_row("SELECT workspace_id, is_remote_run FROM threads WHERE id = ?1", [thread_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional().map_err(db_err)?;
    let (workspace, remote) = row.ok_or_else(|| AppError::NotFound("Không tìm thấy chat đang gọi.".into()))?;
    let workspace = workspace.filter(|_| whole_project && !remote).unwrap_or_default();
    Ok(Reach { thread_id: thread_id.into(), workspace })
}
