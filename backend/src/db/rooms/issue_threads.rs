//! Kho `team_issue_threads`. Mọi hàm chạy được cả trong lẫn ngoài transaction của bên gọi.
use super::{err, list};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};

/// Khóa gom chat: cùng đủ 6 trường thì dùng lại một chat.
#[derive(Clone, Debug, Default)]
pub struct IssueThreadKey {
    pub host_url: String,
    pub room_id: String,
    pub issue_id: String,
    pub workspace_id: String,
    pub agent_id: String,
    pub is_remote_run: bool,
}

#[derive(Clone, Debug)]
pub struct IssueThreadRow {
    pub thread_id: String,
    pub key: IssueThreadKey,
    pub is_current: bool,
    pub done_at: Option<i64>,
    pub created_at: i64,
}

const COLS: &str = "thread_id, host_url, room_id, issue_id, workspace_id, agent_id, is_remote_run, is_current, done_at, created_at";
const BY_KEY: &str = "host_url = ?1 AND room_id = ?2 AND issue_id = ?3 AND workspace_id = ?4 AND agent_id = ?5 \
    AND is_remote_run = ?6 AND is_current = 1";

fn norm(host_url: &str) -> &str {
    host_url.trim_end_matches('/')
}

fn row(r: &Row<'_>) -> rusqlite::Result<IssueThreadRow> {
    let key = IssueThreadKey {
        host_url: r.get(1)?, room_id: r.get(2)?, issue_id: r.get(3)?, workspace_id: r.get(4)?,
        agent_id: r.get(5)?, is_remote_run: r.get(6)?,
    };
    Ok(IssueThreadRow { thread_id: r.get(0)?, key, is_current: r.get(7)?, done_at: r.get(8)?, created_at: r.get(9)? })
}

fn atomic(c: &Connection, f: impl FnOnce() -> Result<(), AppError>) -> Result<(), AppError> {
    let tx = c.is_autocommit().then(|| c.unchecked_transaction()).transpose().map_err(err)?;
    f()?;
    tx.map_or(Ok(()), |t| t.commit().map_err(err))
}

pub fn find_current(c: &Connection, k: &IssueThreadKey) -> Result<Option<IssueThreadRow>, AppError> {
    let sql = format!("SELECT {COLS} FROM team_issue_threads WHERE {BY_KEY}");
    let args = params![norm(&k.host_url), k.room_id, k.issue_id, k.workspace_id, k.agent_id, k.is_remote_run];
    c.query_row(&sql, args, row).optional().map_err(err)
}

/// Đặt `thread_id` làm chat hiện hành của khóa; `done_at` theo Issue (mọi chat của một Issue dùng chung).
pub fn bind_current(c: &Connection, thread_id: &str, k: &IssueThreadKey, now: i64) -> Result<(), AppError> {
    let host = norm(&k.host_url);
    atomic(c, || {
        let sql = format!("UPDATE team_issue_threads SET is_current = 0 WHERE {BY_KEY}");
        c.execute(&sql, params![host, k.room_id, k.issue_id, k.workspace_id, k.agent_id, k.is_remote_run]).map_err(err)?;
        let sql = format!(
            "INSERT INTO team_issue_threads ({COLS}) VALUES (?7,?1,?2,?3,?4,?5,?6,1, COALESCE(
               (SELECT MAX(done_at) FROM team_issue_threads WHERE host_url = ?1 AND room_id = ?2 AND issue_id = ?3),
               (SELECT done_at FROM team_issues WHERE ?1 = '' AND room_id = ?2 AND id = ?3)), ?8)
             ON CONFLICT(thread_id) DO UPDATE SET host_url = ?1, room_id = ?2, issue_id = ?3, workspace_id = ?4,
               agent_id = ?5, is_remote_run = ?6, is_current = 1, done_at = excluded.done_at"
        );
        c.execute(&sql, params![host, k.room_id, k.issue_id, k.workspace_id, k.agent_id, k.is_remote_run, thread_id, now])
            .map_err(err)?;
        Ok(())
    })
}

/// Wrap-up: chat con nhận vai trò hiện hành, giữ nguyên khóa và `done_at`.
pub fn transfer_on_rollover(c: &Connection, old: &str, new: &str, now: i64) -> Result<(), AppError> {
    atomic(c, || {
        let sql = "UPDATE team_issue_threads SET is_current = 0 WHERE thread_id = ?1 AND is_current = 1";
        if c.execute(sql, [old]).map_err(err)? == 0 {
            return Ok(());
        }
        let sql = format!(
            "INSERT INTO team_issue_threads ({COLS}) SELECT ?2, host_url, room_id, issue_id, workspace_id, agent_id,
               is_remote_run, 1, done_at, ?3 FROM team_issue_threads WHERE thread_id = ?1"
        );
        c.execute(&sql, params![old, new, now]).map_err(err)?;
        Ok(())
    })
}

/// `Some` giữ mốc đã có (đồng bộ lặp lại không đẩy lùi hạn dọn); `None` = Issue được mở lại.
pub fn set_done_at(c: &Connection, host_url: &str, room_id: &str, issue_id: &str, done_at: Option<i64>) -> Result<(), AppError> {
    let sql = "UPDATE team_issue_threads SET done_at = CASE WHEN ?4 IS NULL THEN NULL ELSE COALESCE(done_at, ?4) END
               WHERE host_url = ?1 AND room_id = ?2 AND issue_id = ?3";
    c.execute(sql, params![norm(host_url), room_id, issue_id, done_at]).map_err(err)?;
    Ok(())
}

pub fn list_by_issue(c: &Connection, host_url: &str, room_id: &str, issue_id: &str) -> Result<Vec<IssueThreadRow>, AppError> {
    let sql = format!(
        "SELECT {COLS} FROM team_issue_threads WHERE host_url = ?1 AND room_id = ?2 AND issue_id = ?3
         ORDER BY created_at DESC, rowid DESC"
    );
    list(c, &sql, [norm(host_url), room_id, issue_id], row)
}

/// `(host_url, room_id)` của phòng Member còn tham gia và có chat theo Issue, kể cả đã Done (để bắt mở lại).
pub fn list_open_rooms(c: &Connection) -> Result<Vec<(String, String)>, AppError> {
    let sql = "SELECT DISTINCT t.host_url, t.room_id FROM team_issue_threads t JOIN team_joined_rooms j
                 ON rtrim(j.host_url, '/') = t.host_url AND j.room_id = t.room_id ORDER BY 1, 2";
    list(c, sql, [], |r| Ok((r.get(0)?, r.get(1)?)))
}

/// Rời/xóa phòng: coi mọi chat chưa có mốc là Done từ `now`.
pub fn mark_room_done(c: &Connection, host_url: &str, room_id: &str, now: i64) -> Result<(), AppError> {
    let sql = "UPDATE team_issue_threads SET done_at = COALESCE(done_at, ?3) WHERE host_url = ?1 AND room_id = ?2";
    c.execute(sql, params![norm(host_url), room_id, now]).map_err(err)?;
    Ok(())
}
