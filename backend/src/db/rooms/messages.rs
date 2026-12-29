//! Tin nhắn trong kênh của phòng, kèm `seq` và trạng thái `@ping`.
use super::{attachments, err, list, Message};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};

/// Snapshot kèm số tin mới nhất này của phòng, cộng số tin mới nhất của từng kênh.
const SNAPSHOT_LIMIT: i64 = 500;
const CHANNEL_LIMIT: i64 = 100;
const COLS: &str = "id, room_id, channel_id, member_id, sender_name, device_label, body, report_url, branch, \
    created_at, issue_id, kind, seq, target_member_id, reply_to_id, ping_status, commit_sha, target_kind";
const REPLY_TO: &str = "COALESCE((SELECT o.member_id FROM team_messages o
    WHERE o.room_id = team_messages.room_id AND o.id = team_messages.reply_to_id), ''), COALESCE(hold, '')";

/// Chỉ ghi khi kênh thuộc đúng phòng; cấp `seq` trong cùng câu lệnh rồi điền vào `m`.
pub fn insert(conn: &Connection, m: &mut Message) -> Result<(), AppError> {
    let sql = format!(
        "INSERT INTO team_messages ({COLS}) SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,
           (SELECT COALESCE(MAX(seq), 0) + 1 FROM team_messages WHERE room_id = ?2), ?13,?14,?15,?16,?17
         WHERE EXISTS (SELECT 1 FROM team_channels WHERE id = ?3 AND room_id = ?2)
         RETURNING seq, (SELECT o.member_id FROM team_messages o WHERE o.room_id = ?2 AND o.id = ?14)"
    );
    let args = params![m.id, m.room_id, m.channel_id, m.member_id, m.sender_name, m.device_label, m.body,
        m.report_url, m.branch, m.created_at, m.issue_id, m.kind, m.target_member_id, m.reply_to_id,
        m.ping_status, m.commit_sha, m.target_kind];
    let (seq, original) = conn.query_row(&sql, args, |r| Ok((r.get(0)?, r.get::<_, Option<String>>(1)?))).optional().map_err(err)?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy kênh trong phòng này.".into()))?;
    (m.seq, m.reply_to_member_id) = (seq, original.unwrap_or_default());
    Ok(())
}

pub fn recent(conn: &Connection, room_id: &str) -> Result<Vec<Message>, AppError> {
    // Lấy thêm theo từng kênh để kênh ồn không đẩy mất tin của kênh vắng.
    let sql = format!(
        "SELECT {COLS}, {REPLY_TO} FROM team_messages WHERE rowid IN (
           SELECT r FROM (SELECT rowid AS r FROM team_messages WHERE room_id = ?1 AND issue_id = ''
             ORDER BY rowid DESC LIMIT ?2)
           UNION
           SELECT r FROM (SELECT rowid AS r, ROW_NUMBER() OVER (PARTITION BY channel_id ORDER BY rowid DESC) AS n
             FROM team_messages WHERE room_id = ?1 AND issue_id = '') WHERE n <= ?3
         ) ORDER BY rowid"
    );
    let mut found = list(conn, &sql, params![room_id, SNAPSHOT_LIMIT, CHANNEL_LIMIT], row)?;
    attachments::fill(conn, room_id, &mut found)?;
    Ok(found)
}

/// Tin chat chung có `seq` lớn hơn `after_seq`, cũ trước.
pub fn after(conn: &Connection, room_id: &str, after_seq: i64, limit: i64) -> Result<Vec<Message>, AppError> {
    let sql = format!("SELECT {COLS}, {REPLY_TO} FROM team_messages WHERE room_id = ?1 AND issue_id = '' AND seq > ?2 ORDER BY seq LIMIT ?3");
    let mut found = list(conn, &sql, params![room_id, after_seq, limit], row)?;
    attachments::fill(conn, room_id, &mut found)?;
    Ok(found)
}

pub fn latest_seq(conn: &Connection, room_id: &str) -> Result<i64, AppError> {
    let sql = "SELECT COALESCE(MAX(seq), 0) FROM team_messages WHERE room_id = ?1 AND issue_id = ''";
    conn.query_row(sql, [room_id], |r| r.get(0)).map_err(err)
}

pub fn get(conn: &Connection, room_id: &str, id: &str) -> Result<Message, AppError> {
    let sql = format!("SELECT {COLS}, {REPLY_TO} FROM team_messages WHERE room_id = ?1 AND id = ?2");
    let mut message = conn.query_row(&sql, [room_id, id], row).optional().map_err(err)?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy tin nhắn trong phòng này.".into()))?;
    attachments::fill(conn, room_id, std::slice::from_mut(&mut message))?;
    Ok(message)
}

/// Chỉ đổi trạng thái của tin có `@ping`; trả `false` nếu không có tin như vậy.
pub fn set_ping_status(conn: &Connection, room_id: &str, id: &str, status: &str) -> Result<bool, AppError> {
    // Đã chạy hoặc đã trả lời thì hết lý do giữ.
    let sql = "UPDATE team_messages SET ping_status = ?3, hold = CASE WHEN ?3 IN ('working','replied') THEN NULL ELSE hold END
               WHERE id = ?2 AND room_id = ?1 AND target_member_id != ''";
    Ok(conn.execute(sql, [room_id, id, status]).map_err(err)? > 0)
}

/// Giữ chỗ nguyên tử trước khi chạy; `false` nếu ping đã có lượt khác làm hoặc đã trả lời.
pub fn take_ping(conn: &Connection, room_id: &str, id: &str) -> Result<bool, AppError> {
    let sql = "UPDATE team_messages SET ping_status = 'working', hold = NULL WHERE id = ?2 AND room_id = ?1 AND ping_status IN ('sent','acked')";
    Ok(conn.execute(sql, [room_id, id]).map_err(err)? > 0)
}

/// Chuỗi rỗng = bỏ giữ.
pub fn set_hold(conn: &Connection, room_id: &str, id: &str, hold: &str) -> Result<(), AppError> {
    let sql = "UPDATE team_messages SET hold = NULLIF(?3, '') WHERE id = ?2 AND room_id = ?1 AND target_member_id != ''";
    conn.execute(sql, [room_id, id, hold]).map_err(err)?;
    Ok(())
}

pub fn comments(conn: &Connection, room_id: &str, issue_id: &str) -> Result<Vec<Message>, AppError> {
    let sql = format!("SELECT {COLS}, {REPLY_TO} FROM team_messages WHERE room_id = ?1 AND issue_id = ?2 ORDER BY rowid");
    list(conn, &sql, [room_id, issue_id], row)
}

fn row(r: &Row<'_>) -> rusqlite::Result<Message> {
    Ok(Message {
        id: r.get(0)?, room_id: r.get(1)?, channel_id: r.get(2)?, member_id: r.get(3)?,
        sender_name: r.get(4)?, device_label: r.get(5)?, body: r.get(6)?, report_url: r.get(7)?,
        branch: r.get(8)?, created_at: r.get(9)?, issue_id: r.get(10)?, kind: r.get(11)?,
        seq: r.get(12)?, target_member_id: r.get(13)?, reply_to_id: r.get(14)?,
        ping_status: r.get(15)?, commit_sha: r.get(16)?, target_kind: r.get(17)?, reply_to_member_id: r.get(18)?, hold: r.get(19)?,
        attachments: Vec::new(),
    })
}
