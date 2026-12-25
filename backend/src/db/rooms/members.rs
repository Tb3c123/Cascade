//! Thành viên phòng; chỉ lưu SHA-256 của peer token.
use super::{err, list, Member};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};

const COLS: &str = "id, room_id, display_name, device_label, role, joined_at, last_seen_at";

fn row(r: &Row<'_>) -> rusqlite::Result<Member> {
    Ok(Member {
        id: r.get(0)?, room_id: r.get(1)?, display_name: r.get(2)?, device_label: r.get(3)?,
        role: r.get(4)?, joined_at: r.get(5)?, last_seen_at: r.get(6)?,
    })
}

pub fn insert(conn: &Connection, m: &Member, token_hash: Option<&str>) -> Result<(), AppError> {
    conn.execute(
        &format!("INSERT INTO team_members ({COLS}, token_hash) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)"),
        params![m.id, m.room_id, m.display_name, m.device_label, m.role, m.joined_at,
            m.last_seen_at, token_hash],
    )
    .map_err(err)?;
    Ok(())
}

pub fn list_for(conn: &Connection, room_id: &str) -> Result<Vec<Member>, AppError> {
    let sql = format!("SELECT {COLS} FROM team_members WHERE room_id = ?1 AND revoked_at IS NULL ORDER BY joined_at, rowid");
    list(conn, &sql, [room_id], row)
}

pub fn find_by_token(conn: &Connection, room_id: &str, hash: &str) -> Result<Option<Member>, AppError> {
    let sql = format!("SELECT {COLS} FROM team_members WHERE room_id = ?1 AND token_hash = ?2 AND revoked_at IS NULL");
    conn.query_row(&sql, [room_id, hash], row).optional().map_err(err)
}

pub fn find_host(conn: &Connection, room_id: &str) -> Result<Option<Member>, AppError> {
    let sql = format!("SELECT {COLS} FROM team_members WHERE room_id = ?1 AND role = 'host'");
    conn.query_row(&sql, [room_id], row).optional().map_err(err)
}

/// Thu hồi quyền của một Member (không áp dụng cho Host).
pub fn revoke(conn: &Connection, room_id: &str, id: &str, now: i64) -> Result<bool, AppError> {
    let sql = "UPDATE team_members SET revoked_at = ?3
               WHERE room_id = ?1 AND id = ?2 AND role = 'member' AND revoked_at IS NULL";
    Ok(conn.execute(sql, params![room_id, id, now]).map_err(err)? > 0)
}

pub fn touch(conn: &Connection, id: &str, now: i64) -> Result<(), AppError> {
    conn.execute("UPDATE team_members SET last_seen_at = ?2 WHERE id = ?1", params![id, now])
        .map_err(err)?;
    Ok(())
}
