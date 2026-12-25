//! Hộp `@ping` cục bộ `team_peer_pings`.
use crate::db::rooms::{err, list};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PeerPing {
    pub msg_id: String,
    pub joined_room_id: String,
    pub room_id: String,
    pub room_name: String,
    pub host_url: String,
    pub seq: i64,
    pub sender_name: String,
    pub device_label: String,
    pub body: String,
    pub ping_status: String,
    pub created_at: i64,
}

const COLS: &str = "msg_id, joined_room_id, room_id, room_name, host_url, seq, sender_name, device_label, body,
    ping_status, created_at";
const JOINED: &str = "EXISTS (SELECT 1 FROM team_joined_rooms j WHERE j.id = p.joined_room_id)";

fn row(r: &Row<'_>) -> rusqlite::Result<PeerPing> {
    Ok(PeerPing {
        msg_id: r.get(0)?, joined_room_id: r.get(1)?, room_id: r.get(2)?, room_name: r.get(3)?, host_url: r.get(4)?,
        seq: r.get(5)?, sender_name: r.get(6)?, device_label: r.get(7)?, body: r.get(8)?, ping_status: r.get(9)?,
        created_at: r.get(10)?,
    })
}

/// Đã có thì giữ nguyên, nên Host khác không ghi đè được.
pub fn insert(c: &Connection, p: &PeerPing) -> Result<(), AppError> {
    let sql = format!("INSERT OR IGNORE INTO team_peer_pings ({COLS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)");
    c.execute(&sql, params![p.msg_id, p.joined_room_id, p.room_id, p.room_name, p.host_url, p.seq, p.sender_name,
        p.device_label, p.body, p.ping_status, p.created_at]).map_err(err)?;
    Ok(())
}

pub fn open(c: &Connection) -> Result<Vec<PeerPing>, AppError> {
    let sql = format!("SELECT {COLS} FROM team_peer_pings p WHERE ping_status != 'replied' AND {JOINED} ORDER BY created_at DESC, seq DESC");
    list(c, &sql, [], row)
}

/// Giữ chỗ nguyên tử: chỉ ping chưa làm mới chuyển sang `working`.
pub fn take(c: &Connection, msg_id: &str) -> Result<PeerPing, AppError> {
    let sql = format!("SELECT {COLS} FROM team_peer_pings p WHERE msg_id = ?1 AND {JOINED}");
    let ping = c.query_row(&sql, [msg_id], row).optional().map_err(err)?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy ping này.".into()))?;
    let sql = "UPDATE team_peer_pings SET ping_status = 'working' WHERE msg_id = ?1 AND ping_status IN ('sent','acked')";
    if c.execute(sql, [msg_id]).map_err(err)? == 0 {
        return Err(AppError::Conflict("Ping này đang được làm hoặc đã trả lời.".into()));
    }
    Ok(ping)
}

pub fn set_status(c: &Connection, msg_id: &str, status: &str) -> Result<(), AppError> {
    let sql = "UPDATE team_peer_pings SET ping_status = ?2 WHERE msg_id = ?1 AND ping_status != 'replied'";
    c.execute(sql, [msg_id, status]).map_err(err)?;
    Ok(())
}

/// Thấy tin trả lời trong kênh: đóng ping tương ứng của đúng phòng đó.
pub fn mark_replied(c: &Connection, host_url: &str, room_id: &str, msg_id: &str) -> Result<(), AppError> {
    let sql = "UPDATE team_peer_pings SET ping_status = 'replied' WHERE host_url = ?1 AND room_id = ?2 AND msg_id = ?3";
    c.execute(sql, [host_url, room_id, msg_id]).map_err(err)?;
    Ok(())
}

/// Khởi động lại máy: lượt đang làm đã mất, cho bấm chạy lại (cả ping của Host).
pub fn reset_working(c: &Connection) -> Result<(), AppError> {
    c.execute_batch(
        "UPDATE team_peer_pings SET ping_status = 'acked' WHERE ping_status = 'working';
         UPDATE team_messages SET ping_status = 'acked' WHERE ping_status = 'working'
           AND target_member_id IN (SELECT id FROM team_members WHERE role = 'host');",
    )
    .map_err(err)
}
