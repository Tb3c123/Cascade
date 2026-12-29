//! Thành viên phòng; chỉ lưu SHA-256 của peer token.
use super::{err, list, Member};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};

const COLS: &str = "id, room_id, display_name, device_label, role, joined_at, last_seen_at";
/// Cột chỉ đọc khi truy vấn; lúc thêm mới lấy mặc định của bảng.
const READ: &str = "id, room_id, display_name, device_label, role, joined_at, last_seen_at, presence, ai_mode, runtime_seen_at";

fn row(r: &Row<'_>) -> rusqlite::Result<Member> {
    Ok(Member {
        id: r.get(0)?, room_id: r.get(1)?, display_name: r.get(2)?, device_label: r.get(3)?,
        role: r.get(4)?, joined_at: r.get(5)?, last_seen_at: r.get(6)?,
        presence: r.get(7)?, ai_mode: r.get(8)?, runtime_seen_at: r.get(9)?, status: String::new(),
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
    let sql = format!("SELECT {READ} FROM team_members WHERE room_id = ?1 AND revoked_at IS NULL ORDER BY joined_at, rowid");
    list(conn, &sql, [room_id], row)
}

pub fn find_by_token(conn: &Connection, room_id: &str, hash: &str) -> Result<Option<Member>, AppError> {
    let sql = format!("SELECT {READ} FROM team_members WHERE room_id = ?1 AND token_hash = ?2 AND revoked_at IS NULL");
    conn.query_row(&sql, [room_id, hash], row).optional().map_err(err)
}

pub fn find_host(conn: &Connection, room_id: &str) -> Result<Option<Member>, AppError> {
    let sql = format!("SELECT {READ} FROM team_members WHERE room_id = ?1 AND role = 'host'");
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

/// Ghi nhịp tim; trường `None` giữ nguyên. Trả bản ghi sau khi đổi.
pub fn set_presence(conn: &Connection, id: &str, presence: Option<&str>, ai_mode: Option<&str>, now: i64) -> Result<Member, AppError> {
    let sql = format!(
        "UPDATE team_members SET presence = COALESCE(?2, presence), ai_mode = COALESCE(?3, ai_mode), runtime_seen_at = ?4
         WHERE id = ?1 RETURNING {READ}"
    );
    conn.query_row(&sql, params![id, presence, ai_mode, now], row).map_err(err)
}

/// Chủ máy đổi chính sách: áp cho dòng Host của mọi phòng máy này làm chủ.
pub fn set_host_presence(conn: &Connection, presence: &str, ai_mode: &str, now: i64) -> Result<Vec<Member>, AppError> {
    let sql = format!("UPDATE team_members SET presence = ?1, ai_mode = ?2, runtime_seen_at = ?3 WHERE role = 'host' RETURNING {READ}");
    list(conn, &sql, params![presence, ai_mode, now], row)
}

/// Host không tự kéo chính mình nên vòng nền của máy này ghi nhịp tim thay.
pub fn touch_hosts(conn: &Connection, now: i64) -> Result<Vec<Member>, AppError> {
    let sql = format!("UPDATE team_members SET runtime_seen_at = ?1 WHERE role = 'host' RETURNING {READ}");
    list(conn, &sql, [now], row)
}
