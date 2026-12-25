//! Hộp chờ duyệt cục bộ `team_peer_inbox`.
use crate::db::rooms::{err, list, JoinedRoom};
use crate::error::AppError;
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PeerInboxItem {
    pub run_id: String,
    pub joined_room_id: String,
    pub room_id: String,
    pub room_name: String,
    pub host_url: String,
    pub issue_id: String,
    pub issue_code: String,
    pub title: String,
    pub description: String,
    pub branch: String,
    pub requested_by: String,
    pub agent_id: String,
    pub content_hash: String,
    pub status: String,
    pub fetched_at: i64,
}

const COLS: &str = "run_id, joined_room_id, room_id, room_name, host_url, issue_id, issue_code, title,
    description, branch, requested_by, agent_id, content_hash, status, fetched_at";

fn row(r: &Row<'_>) -> rusqlite::Result<PeerInboxItem> {
    Ok(PeerInboxItem {
        run_id: r.get(0)?, joined_room_id: r.get(1)?, room_id: r.get(2)?, room_name: r.get(3)?,
        host_url: r.get(4)?, issue_id: r.get(5)?, issue_code: r.get(6)?, title: r.get(7)?,
        description: r.get(8)?, branch: r.get(9)?, requested_by: r.get(10)?, agent_id: r.get(11)?,
        content_hash: r.get(12)?, status: r.get(13)?, fetched_at: r.get(14)?,
    })
}

/// Mục đã bỏ qua giữ nguyên, trừ khi nội dung đổi. Host khác không ghi đè được mục của Host này.
pub fn upsert(conn: &Connection, i: &PeerInboxItem) -> Result<(), AppError> {
    let sql = format!(
        "INSERT INTO team_peer_inbox ({COLS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,'pending',?14)
         ON CONFLICT(run_id) DO UPDATE SET joined_room_id = ?2, room_name = ?4, issue_code = ?7, title = ?8,
           description = ?9, branch = ?10, requested_by = ?11, agent_id = ?12, content_hash = ?13, fetched_at = ?14,
           status = CASE WHEN content_hash <> ?13 THEN 'pending' ELSE status END
         WHERE host_url = ?5 AND room_id = ?3"
    );
    conn.execute(&sql, params![i.run_id, i.joined_room_id, i.room_id, i.room_name, i.host_url, i.issue_id,
        i.issue_code, i.title, i.description, i.branch, i.requested_by, i.agent_id, i.content_hash, i.fetched_at])
        .map_err(err)?;
    Ok(())
}

/// Bỏ mục chờ của phòng mà Host không còn xếp hàng (đã hủy hoặc đã có máy nhận).
pub fn prune(conn: &Connection, room: &JoinedRoom, keep: &[String]) -> Result<(), AppError> {
    let keep = serde_json::to_string(keep).unwrap_or_else(|_| "[]".into());
    let sql = "DELETE FROM team_peer_inbox WHERE host_url = ?1 AND room_id = ?2 AND status = 'pending'
               AND run_id NOT IN (SELECT value FROM json_each(?3))";
    conn.execute(sql, params![room.host_url, room.room_id, keep]).map_err(err)?;
    Ok(())
}

pub fn pending(conn: &Connection) -> Result<Vec<PeerInboxItem>, AppError> {
    let sql = format!(
        "SELECT {COLS} FROM team_peer_inbox p WHERE status = 'pending' AND EXISTS
           (SELECT 1 FROM team_joined_rooms j WHERE j.host_url = p.host_url AND j.room_id = p.room_id)
         ORDER BY fetched_at DESC, rowid DESC"
    );
    list(conn, &sql, [], row)
}

pub fn get_pending(conn: &Connection, run_id: &str) -> Result<PeerInboxItem, AppError> {
    pending(conn)?.into_iter().find(|i| i.run_id == run_id)
        .ok_or_else(|| AppError::NotFound("Không còn mục chờ duyệt này.".into()))
}

pub fn set_status(conn: &Connection, run_id: &str, status: &str) -> Result<(), AppError> {
    conn.execute("UPDATE team_peer_inbox SET status = ?2 WHERE run_id = ?1", [run_id, status]).map_err(err)?;
    Ok(())
}

/// Số lượt Agent này đã chạy trên máy này kể từ `since`.
pub fn count_local_runs_24h(conn: &Connection, agent_id: &str, since: i64) -> Result<i64, AppError> {
    let sql = "SELECT COUNT(*) FROM team_local_runs WHERE agent_id = ?1 AND approved_at >= ?2";
    conn.query_row(sql, params![agent_id, since], |r| r.get(0)).map_err(err)
}
