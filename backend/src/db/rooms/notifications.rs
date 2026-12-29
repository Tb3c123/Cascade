//! Kho chuông thông báo cục bộ: ghi (chống trùng), đọc, đánh dấu đã đọc và dọn.
mod events;
pub use events::{agent_run, auto_plan, chat, run_end, Chat};

use super::{err, list as rows};
use crate::auth::unix_now;
use crate::error::AppError;
use rusqlite::{params, Connection, Row};
use serde::Serialize;

const KEEP: i64 = 500;
const BODY_MAX: usize = 200;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Notification {
    pub id: i64,
    #[serde(skip)]
    pub dedupe_key: String,
    /// `message` | `ping` | `reply` | `run_done` | `run_failed`.
    pub kind: String,
    pub title: String,
    pub body: String,
    pub thread_id: String,
    pub host_url: String,
    pub room_id: String,
    pub channel_id: String,
    pub issue_id: String,
    pub message_id: String,
    pub created_at: i64,
    pub read_at: Option<i64>,
}

/// Cách chọn mục cần đánh dấu đã đọc.
pub enum Mark {
    Ids(Vec<i64>),
    UpTo(i64),
    Thread(String),
    Channel { host_url: String, room_id: String, channel_id: String },
}

const COLS: &str = "kind, title, body, thread_id, host_url, room_id, channel_id, issue_id, message_id, created_at, \
    dedupe_key, id, read_at";

fn row(r: &Row<'_>) -> rusqlite::Result<Notification> {
    Ok(Notification {
        kind: r.get(0)?, title: r.get(1)?, body: r.get(2)?, thread_id: r.get(3)?, host_url: r.get(4)?,
        room_id: r.get(5)?, channel_id: r.get(6)?, issue_id: r.get(7)?, message_id: r.get(8)?,
        created_at: r.get(9)?, dedupe_key: r.get(10)?, id: r.get(11)?, read_at: r.get(12)?,
    })
}

/// Trùng `dedupe_key` thì bỏ qua; chỉ giữ 500 mục mới nhất. `id`, `created_at`, `read_at` do kho đặt.
pub fn record(c: &Connection, n: &Notification) -> Result<(), AppError> {
    let clip = |s: &str, max: usize| s.chars().take(max).collect::<String>();
    let sql = "INSERT OR IGNORE INTO notifications (kind, title, body, thread_id, host_url, room_id, channel_id,
        issue_id, message_id, created_at, dedupe_key) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)";
    let added = c.execute(sql, params![n.kind, clip(&n.title, 160), clip(&n.body, BODY_MAX), n.thread_id, n.host_url,
        n.room_id, n.channel_id, n.issue_id, n.message_id, unix_now(), n.dedupe_key]).map_err(err)?;
    if added > 0 {
        let prune = "DELETE FROM notifications WHERE id <= (SELECT id FROM notifications ORDER BY id DESC LIMIT 1 OFFSET ?1)";
        c.execute(prune, [KEEP]).map_err(err)?;
    }
    Ok(())
}

/// `(mục có id > after_id, mới trước; số chưa đọc; id lớn nhất)`.
pub fn list(c: &Connection, after_id: i64, limit: i64) -> Result<(Vec<Notification>, i64, i64), AppError> {
    let sql = format!("SELECT {COLS} FROM notifications WHERE id > ?1 ORDER BY id DESC LIMIT ?2");
    let items = rows(c, &sql, params![after_id, limit], row)?;
    let sql = "SELECT COUNT(*) FILTER (WHERE read_at IS NULL), COALESCE(MAX(id), 0) FROM notifications";
    let (unread, latest) = c.query_row(sql, [], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
    Ok((items, unread, latest))
}

pub fn mark_read(c: &Connection, mark: &Mark) -> Result<(), AppError> {
    let now = unix_now();
    let set = "UPDATE notifications SET read_at = ?1 WHERE read_at IS NULL AND";
    match mark {
        Mark::Ids(ids) => {
            let ids = serde_json::to_string(ids).unwrap_or_else(|_| "[]".into());
            c.execute(&format!("{set} id IN (SELECT value FROM json_each(?2))"), params![now, ids])
        }
        Mark::UpTo(id) => c.execute(&format!("{set} id <= ?2"), params![now, id]),
        Mark::Thread(id) => c.execute(&format!("{set} thread_id = ?2"), params![now, id]),
        Mark::Channel { host_url, room_id, channel_id } => c.execute(
            &format!("{set} host_url = ?2 AND room_id = ?3 AND channel_id = ?4 AND issue_id = ''"),
            params![now, host_url, room_id, channel_id],
        ),
    }
    .map_err(err)?;
    Ok(())
}

pub fn delete_for_thread(c: &Connection, thread_id: &str) -> Result<(), AppError> {
    c.execute("DELETE FROM notifications WHERE thread_id = ?1 AND ?1 != ''", [thread_id]).map_err(err)?;
    Ok(())
}

/// `host_url` rỗng = phòng do máy này làm Host.
pub fn delete_for_room(c: &Connection, host_url: &str, room_id: &str) -> Result<(), AppError> {
    c.execute("DELETE FROM notifications WHERE host_url = ?1 AND room_id = ?2", [host_url, room_id]).map_err(err)?;
    Ok(())
}
