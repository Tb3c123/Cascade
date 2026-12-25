//! Tin nhắn trong kênh của phòng.
use super::{err, list, Message};
use crate::error::AppError;
use rusqlite::{params, Connection, Row};

/// Snapshot chỉ kèm số tin mới nhất này.
const SNAPSHOT_LIMIT: i64 = 500;
const COLS: &str =
    "id, room_id, channel_id, member_id, sender_name, device_label, body, report_url, branch, created_at, issue_id, kind";

/// Chỉ ghi khi kênh thuộc đúng phòng.
pub fn insert(conn: &Connection, m: &Message) -> Result<(), AppError> {
    let n = conn
        .execute(
            &format!(
                "INSERT INTO team_messages ({COLS}) SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12
                 WHERE EXISTS (SELECT 1 FROM team_channels WHERE id = ?3 AND room_id = ?2)"
            ),
            params![m.id, m.room_id, m.channel_id, m.member_id, m.sender_name, m.device_label,
                m.body, m.report_url, m.branch, m.created_at, m.issue_id, m.kind],
        )
        .map_err(err)?;
    if n == 0 {
        return Err(AppError::NotFound("Không tìm thấy kênh trong phòng này.".into()));
    }
    Ok(())
}

pub fn recent(conn: &Connection, room_id: &str) -> Result<Vec<Message>, AppError> {
    let sql = format!(
        "SELECT {COLS} FROM (SELECT {COLS}, rowid AS seq FROM team_messages WHERE room_id = ?1
         AND issue_id = '' ORDER BY rowid DESC LIMIT ?2) ORDER BY seq"
    );
    list(conn, &sql, params![room_id, SNAPSHOT_LIMIT], row)
}

pub fn comments(conn: &Connection, room_id: &str, issue_id: &str) -> Result<Vec<Message>, AppError> {
    let sql = format!("SELECT {COLS} FROM team_messages WHERE room_id = ?1 AND issue_id = ?2 ORDER BY rowid");
    list(conn, &sql, [room_id, issue_id], row)
}

fn row(r: &Row<'_>) -> rusqlite::Result<Message> {
    Ok(Message {
        id: r.get(0)?, room_id: r.get(1)?, channel_id: r.get(2)?, member_id: r.get(3)?,
        sender_name: r.get(4)?, device_label: r.get(5)?, body: r.get(6)?, report_url: r.get(7)?,
        branch: r.get(8)?, created_at: r.get(9)?, issue_id: r.get(10)?, kind: r.get(11)?,
    })
}
