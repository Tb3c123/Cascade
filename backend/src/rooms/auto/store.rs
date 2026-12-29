//! SQL của lượt tự động: ping còn chờ (Host và Member), `hold` và kế hoạch chờ duyệt.
//! Cả hai phía dùng chung `team_peer_pings`; `host_url` rỗng = máy này là Host.
use super::Key;
use crate::db::rooms::{err, list, messages};
use crate::error::AppError;
use crate::rooms::peer_runtime::ping_store::{self, PeerPing};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

const UNTRIED: &str = "NOT EXISTS (SELECT 1 FROM team_ai_ledger l WHERE l.host_url = p.host_url AND l.room_id = p.room_id AND l.msg_id = p.msg_id)";

impl<'a> Key<'a> {
    pub(super) fn of(p: &'a PeerPing) -> Self {
        Key { host_url: &p.host_url, room_id: &p.room_id, msg_id: &p.msg_id }
    }
}

/// Ping nhờ AI còn chờ, chưa từng tự chạy và chưa bị giữ; cũ trước.
pub fn candidates(c: &Connection) -> Result<Vec<PeerPing>, AppError> {
    let sql = format!(
        "WITH p (msg_id, joined_room_id, room_id, room_name, host_url, seq, sender_name, device_label, body, created_at,
              sender_member_id, channel_id) AS (
           SELECT msg_id, joined_room_id, room_id, room_name, host_url, seq, sender_name, device_label, body, created_at,
             sender_member_id, channel_id FROM team_peer_pings p
             WHERE host_url != '' AND ping_status IN ('sent','acked') AND COALESCE(hold, '') = ''
               AND EXISTS (SELECT 1 FROM team_joined_rooms j WHERE j.id = p.joined_room_id)
           UNION ALL
           SELECT m.id, '', m.room_id, r.name, '', m.seq, m.sender_name, m.device_label, m.body, m.created_at,
             m.member_id, m.channel_id FROM team_messages m
             JOIN team_rooms r ON r.id = m.room_id
             JOIN team_members h ON h.id = m.target_member_id AND h.role = 'host'
             WHERE m.issue_id = '' AND m.target_kind != 'human' AND m.ping_status IN ('sent','acked') AND m.hold IS NULL
         ) SELECT * FROM p WHERE {UNTRIED} ORDER BY created_at, seq"
    );
    list(c, &sql, [], |r| {
        Ok(PeerPing {
            msg_id: r.get(0)?, joined_room_id: r.get(1)?, room_id: r.get(2)?, room_name: r.get(3)?, host_url: r.get(4)?,
            seq: r.get(5)?, sender_name: r.get(6)?, device_label: r.get(7)?, body: r.get(8)?, created_at: r.get(9)?,
            sender_member_id: r.get(10)?, channel_id: r.get(11)?, ping_status: "acked".into(), hold: String::new(),
        })
    })
}

pub fn halted(c: &Connection, p: &PeerPing) -> Result<bool, AppError> {
    let sql = if p.host_url.is_empty() {
        "SELECT EXISTS (SELECT 1 FROM team_rooms WHERE id = ?2 AND ?1 = '' AND ai_halted_at IS NOT NULL)"
    } else {
        "SELECT EXISTS (SELECT 1 FROM team_joined_rooms WHERE host_url = ?1 AND room_id = ?2 AND ai_halted_at IS NOT NULL)"
    };
    c.query_row(sql, [&p.host_url, &p.room_id], |r| r.get(0)).map_err(err)
}

/// Ghi trạng thái và `hold` (rỗng = bỏ giữ); tin đã `replied` giữ nguyên. Host ghi cả vào tin của phòng.
pub fn set_state(c: &Connection, p: &PeerPing, status: &str, hold: &str) -> Result<(), AppError> {
    ping_store::insert(c, p)?;
    let sql = "UPDATE team_peer_pings SET ping_status = ?2, hold = NULLIF(?3, '') WHERE msg_id = ?1 AND ping_status != 'replied'";
    c.execute(sql, [&p.msg_id, status, hold]).map_err(err)?;
    if p.host_url.is_empty() && messages::get(c, &p.room_id, &p.msg_id)?.ping_status != "replied" {
        messages::set_ping_status(c, &p.room_id, &p.msg_id, status)?;
        messages::set_hold(c, &p.room_id, &p.msg_id, hold)?;
    }
    Ok(())
}

/// Giữ chỗ nguyên tử như nút chạy tay: chỉ ping chưa ai làm mới chuyển sang `working`.
pub fn take(c: &Connection, p: &PeerPing) -> Result<bool, AppError> {
    if p.host_url.is_empty() {
        let taken = messages::take_ping(c, &p.room_id, &p.msg_id)?;
        if taken { set_state(c, p, "working", "")?; }
        return Ok(taken);
    }
    match ping_store::take(c, &p.msg_id) {
        Ok(_) => Ok(true),
        Err(AppError::Conflict(_) | AppError::NotFound(_)) => Ok(false),
        Err(e) => Err(e),
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Plan {
    pub msg_id: String,
    pub room_id: String,
    pub host_url: String,
    /// `plan_ready` | `limit`.
    pub hold: String,
    pub thread_id: String,
    pub plan_hash: String,
    #[serde(skip)]
    pub head: String,
}

pub fn save_plan(c: &Connection, msg_id: &str, thread_id: &str, hash: &str, head: &str) -> Result<(), AppError> {
    let sql = "UPDATE team_peer_pings SET plan_thread_id = ?2, plan_hash = ?3, plan_head = ?4 WHERE msg_id = ?1";
    c.execute(sql, params![msg_id, thread_id, hash, head]).map_err(err)?;
    Ok(())
}

/// Ping đang giữ chờ chủ máy, chưa được trả lời.
pub fn held(c: &Connection) -> Result<Vec<Plan>, AppError> {
    let sql = "SELECT msg_id, room_id, host_url, hold, COALESCE(plan_thread_id, ''), COALESCE(plan_hash, ''), COALESCE(plan_head, '')
        FROM team_peer_pings p WHERE hold IN ('plan_ready','limit') AND ping_status != 'replied' AND CASE WHEN host_url = ''
          THEN EXISTS (SELECT 1 FROM team_messages m WHERE m.id = p.msg_id AND m.ping_status != 'replied' AND m.hold IS NOT NULL)
          ELSE EXISTS (SELECT 1 FROM team_joined_rooms j WHERE j.id = p.joined_room_id) END
        ORDER BY created_at DESC";
    list(c, sql, [], |r| {
        Ok(Plan { msg_id: r.get(0)?, room_id: r.get(1)?, host_url: r.get(2)?, hold: r.get(3)?,
            thread_id: r.get(4)?, plan_hash: r.get(5)?, head: r.get(6)? })
    })
}

pub fn ping(c: &Connection, msg_id: &str) -> Result<PeerPing, AppError> {
    let sql = "SELECT msg_id, joined_room_id, room_id, room_name, host_url, seq, sender_name, device_label, body,
        created_at, sender_member_id, channel_id, ping_status, COALESCE(hold, '') FROM team_peer_pings WHERE msg_id = ?1";
    c.query_row(sql, [msg_id], |r| {
        Ok(PeerPing {
            msg_id: r.get(0)?, joined_room_id: r.get(1)?, room_id: r.get(2)?, room_name: r.get(3)?, host_url: r.get(4)?,
            seq: r.get(5)?, sender_name: r.get(6)?, device_label: r.get(7)?, body: r.get(8)?, created_at: r.get(9)?,
            sender_member_id: r.get(10)?, channel_id: r.get(11)?, ping_status: r.get(12)?, hold: r.get(13)?,
        })
    })
    .optional()
    .map_err(err)?
    .ok_or_else(|| AppError::NotFound("Không tìm thấy ping này.".into()))
}
