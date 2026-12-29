//! Danh sách thread theo phạm vi Sidebar: cá nhân, Teams hoặc tất cả.
use super::{map_err, row_to_thread, ThreadRow, SELECT_THREAD};
use crate::error::AppError;
use rusqlite::params;
use rusqlite::Connection;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scope {
    /// Chat cá nhân và lịch chạy; ẩn `team_ping`/`team_issue`.
    #[default]
    Personal,
    Team,
    /// Chat cá nhân và lịch chạy đã cất kho, mới cất đứng trước.
    Archived,
    All,
}

impl Scope {
    pub fn parse(raw: Option<&str>) -> Result<Self, AppError> {
        match raw.unwrap_or("personal") {
            "personal" => Ok(Self::Personal),
            "team" => Ok(Self::Team),
            "all" => Ok(Self::All),
            "archived" => Ok(Self::Archived),
            other => Err(AppError::BadRequest(format!("scope không hợp lệ: {other}"))),
        }
    }

    fn filter(self) -> &'static str {
        match self {
            Self::Personal => "kind IN ('personal','schedule') AND archived_at IS NULL",
            Self::Team => "kind IN ('team_ping','team_issue') AND archived_at IS NULL",
            Self::Archived => "kind IN ('personal','schedule') AND archived_at IS NOT NULL",
            Self::All => "1 = 1",
        }
    }

    /// Cột sắp xếp, cũng là mốc phân trang.
    fn order_col(self) -> &'static str {
        if self == Self::Archived { "archived_at" } else { "updated_at" }
    }

    pub fn cursor_of(self, t: &ThreadRow) -> Option<i64> {
        if self == Self::Archived { t.archived_at } else { Some(t.updated_at) }
    }
}

pub fn list_threads(conn: &Connection, scope: Scope, query: Option<&str>, cursor: Option<i64>, limit: usize) -> Result<Vec<ThreadRow>, AppError> {
    let q = query.map(|s| format!("%{}%", s.trim())).unwrap_or_default();
    let has_q = !q.is_empty() && q != "%%";
    let cap = (limit.clamp(1, 100) + 1) as i64;
    let cur = cursor.unwrap_or(i64::MAX);
    let mut stmt = conn
        .prepare(&format!(
            "{SELECT_THREAD}
             WHERE {col} < ?1 AND {filter}
               AND (?2 = 0 OR title LIKE ?3 OR COALESCE(workspace_id,'') LIKE ?3
                    OR EXISTS (SELECT 1 FROM messages m WHERE m.thread_id = threads.id AND m.content LIKE ?3))
             ORDER BY {col} DESC, id DESC LIMIT ?4",
            col = scope.order_col(), filter = scope.filter()
        ))
        .map_err(|e| map_err("prepare list_threads", e))?;
    let flag: i64 = if has_q { 1 } else { 0 };
    let rows = stmt
        .query_map(params![cur, flag, q, cap], row_to_thread)
        .map_err(|e| map_err("query list_threads", e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| map_err("collect list_threads", e))
}

/// Mọi thread đang ghim trong phạm vi, không bị cắt theo trang.
/// Kho cất không có khu ghim riêng: chat ghim đã cất nằm trong danh sách chính.
pub fn list_pinned(conn: &Connection, scope: Scope) -> Result<Vec<ThreadRow>, AppError> {
    if scope == Scope::Archived {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare(&format!(
            "{SELECT_THREAD} WHERE pinned_at IS NOT NULL AND {} ORDER BY pinned_at DESC, id DESC",
            scope.filter()
        ))
        .map_err(|e| map_err("prepare list_pinned", e))?;
    let rows = stmt.query_map([], row_to_thread).map_err(|e| map_err("query list_pinned", e))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| map_err("collect list_pinned", e))
}
