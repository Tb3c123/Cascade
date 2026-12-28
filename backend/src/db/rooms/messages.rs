//! Tin nhắn trong kênh của phòng, kèm `seq` và trạng thái `@ping`.
use super::{attachments, err, list, Message};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};

/// Snapshot chỉ kèm số tin mới nhất này.
const SNAPSHOT_LIMIT: i64 = 500;
const COLS: &str = "id, room_id, channel_id, member_id, sender_name, device_label, body, report_url, branch, \
    created_at, issue_id, kind, seq, target_member_id, reply_to_id, ping_status, commit_sha";

/// Đọc: mọi tin hiện ở kênh đầu tiên của phòng, tin cũ ở kênh phụ không bị ẩn (CSDL giữ nguyên).
const READ: &str = "id, room_id, (SELECT c.id FROM team_channels c WHERE c.room_id = team_messages.room_id
    ORDER BY c.created_at, c.rowid LIMIT 1) AS channel_id, member_id, sender_name, device_label, body, report_url,
    branch, created_at, issue_id, kind, seq, target_member_id, reply_to_id, ping_status, commit_sha";

/// Chỉ ghi khi kênh thuộc đúng phòng; cấp `seq` trong cùng câu lệnh rồi điền vào `m`.
pub fn insert(conn: &Connection, m: &mut Message) -> Result<(), AppError> {
    let sql = format!(
        "INSERT INTO team_messages ({COLS}) SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,
           (SELECT COALESCE(MAX(seq), 0) + 1 FROM team_messages WHERE room_id = ?2), ?13,?14,?15,?16
         WHERE EXISTS (SELECT 1 FROM team_channels WHERE id = ?3 AND room_id = ?2) RETURNING seq"
    );
    let args = params![m.id, m.room_id, m.channel_id, m.member_id, m.sender_name, m.device_label, m.body,
        m.report_url, m.branch, m.created_at, m.issue_id, m.kind, m.target_member_id, m.reply_to_id,
        m.ping_status, m.commit_sha];
    m.seq = conn.query_row(&sql, args, |r| r.get(0)).optional().map_err(err)?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy kênh trong phòng này.".into()))?;
    Ok(())
}

pub fn recent(conn: &Connection, room_id: &str) -> Result<Vec<Message>, AppError> {
    let sql = format!(
        "SELECT {COLS} FROM (SELECT {READ}, rowid AS pos FROM team_messages WHERE room_id = ?1
         AND issue_id = '' ORDER BY rowid DESC LIMIT ?2) ORDER BY pos"
    );
    let mut found = list(conn, &sql, params![room_id, SNAPSHOT_LIMIT], row)?;
    attachments::fill(conn, room_id, &mut found)?;
    Ok(found)
}

/// Tin chat chung có `seq` lớn hơn `after_seq`, cũ trước.
pub fn after(conn: &Connection, room_id: &str, after_seq: i64, limit: i64) -> Result<Vec<Message>, AppError> {
    let sql = format!("SELECT {READ} FROM team_messages WHERE room_id = ?1 AND issue_id = '' AND seq > ?2 ORDER BY seq LIMIT ?3");
    let mut found = list(conn, &sql, params![room_id, after_seq, limit], row)?;
    attachments::fill(conn, room_id, &mut found)?;
    Ok(found)
}

pub fn latest_seq(conn: &Connection, room_id: &str) -> Result<i64, AppError> {
    let sql = "SELECT COALESCE(MAX(seq), 0) FROM team_messages WHERE room_id = ?1 AND issue_id = ''";
    conn.query_row(sql, [room_id], |r| r.get(0)).map_err(err)
}

pub fn get(conn: &Connection, room_id: &str, id: &str) -> Result<Message, AppError> {
    let sql = format!("SELECT {READ} FROM team_messages WHERE room_id = ?1 AND id = ?2");
    let mut message = conn.query_row(&sql, [room_id, id], row).optional().map_err(err)?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy tin nhắn trong phòng này.".into()))?;
    attachments::fill(conn, room_id, std::slice::from_mut(&mut message))?;
    Ok(message)
}

/// Chỉ đổi trạng thái của tin có `@ping`; trả `false` nếu không có tin như vậy.
pub fn set_ping_status(conn: &Connection, room_id: &str, id: &str, status: &str) -> Result<bool, AppError> {
    let sql = "UPDATE team_messages SET ping_status = ?3 WHERE id = ?2 AND room_id = ?1 AND target_member_id != ''";
    Ok(conn.execute(sql, [room_id, id, status]).map_err(err)? > 0)
}

/// Giữ chỗ nguyên tử trước khi chạy; `false` nếu ping đã có lượt khác làm hoặc đã trả lời.
pub fn take_ping(conn: &Connection, room_id: &str, id: &str) -> Result<bool, AppError> {
    let sql = "UPDATE team_messages SET ping_status = 'working' WHERE id = ?2 AND room_id = ?1 AND ping_status IN ('sent','acked')";
    Ok(conn.execute(sql, [room_id, id]).map_err(err)? > 0)
}

pub fn comments(conn: &Connection, room_id: &str, issue_id: &str) -> Result<Vec<Message>, AppError> {
    let sql = format!("SELECT {READ} FROM team_messages WHERE room_id = ?1 AND issue_id = ?2 ORDER BY rowid");
    list(conn, &sql, [room_id, issue_id], row)
}

fn row(r: &Row<'_>) -> rusqlite::Result<Message> {
    Ok(Message {
        id: r.get(0)?, room_id: r.get(1)?, channel_id: r.get(2)?, member_id: r.get(3)?,
        sender_name: r.get(4)?, device_label: r.get(5)?, body: r.get(6)?, report_url: r.get(7)?,
        branch: r.get(8)?, created_at: r.get(9)?, issue_id: r.get(10)?, kind: r.get(11)?,
        seq: r.get(12)?, target_member_id: r.get(13)?, reply_to_id: r.get(14)?,
        ping_status: r.get(15)?, commit_sha: r.get(16)?,
        attachments: Vec::new(),
    })
}
