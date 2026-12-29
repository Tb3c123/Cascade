//! Phân loại phiên gốc theo vòng đời (chỉ xem trước, không xóa và không ghi gì).
use super::{inventory, protect, Conversation};
use crate::auth::unix_now;
use crate::config::AppConfig;
use crate::db::{lifecycle_repo, lifecycle_repo::Lifecycle, Db};
use crate::error::AppError;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize)]
pub struct Item {
    pub cli: String,
    pub native_id: String,
    pub title: String,
    pub kind: String,
    /// `protected_oracle` | `frozen` | `scheduled` | `active`.
    pub status: &'static str,
    pub delete_after: Option<i64>,
    pub reason: String,
}

#[derive(Default, Serialize)]
pub struct Summary {
    pub protected_oracle: usize,
    pub frozen: usize,
    pub scheduled_cleanup: usize,
    pub active: usize,
}

struct Thread { title: String, workspace_id: Option<String>, kind: String, pinned: bool }

/// `personal` và `schedule` không tự dọn.
pub(super) fn ttl(kind: &str) -> Option<i64> {
    match kind {
        "team_ping" => Some(600),
        "team_issue" => Some(7 * 86_400),
        "worker" => Some(86_400),
        _ => None,
    }
}

/// Mốc dọn. Phiên Issue tính từ `max(done_at, last_used_at)`; chưa Done hoặc không truy ra Issue thì `None`.
/// Dòng `deleting` đã gỡ liên kết nên vẫn dọn cho xong dù Issue được mở lại sau đó.
pub(super) fn deadline(row: &Lifecycle) -> Option<i64> {
    let secs = ttl(&row.kind)?;
    let from = match row.issue_done {
        _ if row.kind != "team_issue" || row.state == "deleting" => row.last_used_at,
        Some(Some(done)) => done.max(row.last_used_at),
        _ => return None,
    };
    Some(from + secs)
}

fn threads(conn: &Connection) -> Result<HashMap<String, Thread>, AppError> {
    let err = |e: rusqlite::Error| AppError::Internal(format!("lifecycle threads: {e}"));
    let mut stmt = conn.prepare("SELECT id, title, workspace_id, kind, pinned_at IS NOT NULL FROM threads").map_err(err)?;
    let rows = stmt.query_map([], |r| {
        Ok((r.get(0)?, Thread { title: r.get(1)?, workspace_id: r.get(2)?, kind: r.get(3)?, pinned: r.get(4)? }))
    }).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

fn classify(c: Conversation, row: Option<&Lifecycle>, thread: Option<&Thread>, now: i64) -> Item {
    let kind = row.map(|r| r.kind.clone()).or_else(|| thread.map(|t| t.kind.clone())).unwrap_or_else(|| "unknown".into());
    let guard = protect::check_conversation(&c, thread.map(|t| t.title.as_str()), thread.and_then(|t| t.workspace_id.as_deref()));
    let busy = matches!(c.lock, Some("running" | "unknown" | "pinned"));
    let (status, delete_after, reason) = if let Err(e) = guard {
        ("protected_oracle", None, e.to_string())
    } else if let Some(row) = row {
        match ttl(&row.kind) {
            _ if busy => ("active", None, "Đang chạy hoặc đang khóa.".into()),
            _ if row.kind != "worker" && thread.is_some_and(|t| t.pinned) => ("active", None, "Chat đang được ghim.".into()),
            None => ("active", None, "Loại này không tự dọn.".into()),
            Some(_) => match deadline(row) {
                Some(due) => {
                    let why = if due <= now { "Đã quá hạn, sẽ được dọn." } else { "Chờ tới hạn dọn." };
                    ("scheduled", Some(due), why.into())
                }
                None if row.issue_done.is_none() => ("frozen", None, "Không truy ra Issue: không tự dọn.".into()),
                None => ("active", None, "Issue chưa hoàn thành.".into()),
            },
        }
    } else {
        ("frozen", None, "Phiên cũ, gắn tay hoặc từ bên ngoài: không tự dọn.".into())
    };
    Item { cli: c.cli, native_id: c.native_id, title: c.title, kind, status, delete_after, reason }
}

pub async fn report(db: &Db, config: &AppConfig) -> Result<(Summary, Vec<Item>), AppError> {
    let found = inventory::collect(db, config).await?;
    let (rows, threads) = db.run(|conn| Ok((lifecycle_repo::all(conn)?, threads(conn)?))).await?;
    let items: Vec<Item> = tokio::task::spawn_blocking(move || {
        let now = unix_now();
        found.into_iter().map(|c| {
            let row = rows.get(&(c.cli.clone(), c.native_id.clone()));
            let tid = c.thread_id.as_ref().or_else(|| row.and_then(|r| r.thread_id.as_ref()));
            let thread = tid.and_then(|id| threads.get(id));
            classify(c, row, thread, now)
        }).collect()
    }).await.map_err(|e| AppError::Internal(format!("lifecycle report: {e}")))?;
    let mut sum = Summary::default();
    for item in &items {
        match item.status {
            "protected_oracle" => sum.protected_oracle += 1,
            "frozen" => sum.frozen += 1,
            "scheduled" => sum.scheduled_cleanup += 1,
            _ => sum.active += 1,
        }
    }
    Ok((sum, items))
}
