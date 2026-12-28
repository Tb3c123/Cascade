//! Kênh chat của phòng: kênh tạo sớm nhất là mặc định; chỉ lưu trữ, không xóa.
use super::{err, list, Channel};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};

const COLS: &str = "id, room_id, name, description, created_at, archived_at";

fn row(r: &Row<'_>) -> rusqlite::Result<Channel> {
    Ok(Channel {
        id: r.get(0)?, room_id: r.get(1)?, name: r.get(2)?, description: r.get(3)?,
        created_at: r.get(4)?, archived_at: r.get(5)?,
    })
}

pub fn insert(conn: &Connection, c: &Channel) -> Result<(), AppError> {
    let sql = format!("INSERT INTO team_channels ({COLS}) VALUES (?1,?2,?3,?4,?5,?6)");
    conn.execute(&sql, params![c.id, c.room_id, c.name, c.description, c.created_at, c.archived_at]).map_err(err)?;
    Ok(())
}

/// Mọi kênh kể cả đã lưu trữ; phần tử đầu là kênh mặc định.
pub fn list_for(conn: &Connection, room_id: &str) -> Result<Vec<Channel>, AppError> {
    let sql = format!("SELECT {COLS} FROM team_channels WHERE room_id = ?1 ORDER BY created_at, rowid");
    list(conn, &sql, [room_id], row)
}

pub fn update(conn: &Connection, c: &Channel) -> Result<(), AppError> {
    let sql = "UPDATE team_channels SET name = ?3, description = ?4, archived_at = ?5 WHERE id = ?1 AND room_id = ?2";
    conn.execute(sql, params![c.id, c.room_id, c.name, c.description, c.archived_at]).map_err(err)?;
    Ok(())
}

pub fn is_open(conn: &Connection, room_id: &str, id: &str) -> Result<bool, AppError> {
    Ok(list_for(conn, room_id)?.iter().any(|c| c.id == id && c.archived_at.is_none()))
}

/// Chọn kênh cho tin mới: kênh của tin gốc, rồi `wanted`, rồi mặc định. Kênh đã lưu trữ hoặc
/// không tồn tại thì rơi về bậc sau chứ không báo lỗi, để kết quả lượt chạy không bị mất.
pub fn resolve(conn: &Connection, room_id: &str, wanted: &str, reply_to_id: &str) -> Result<String, AppError> {
    let sql = "SELECT channel_id FROM team_messages WHERE room_id = ?1 AND id = ?2";
    let original: Option<String> =
        conn.query_row(sql, [room_id, reply_to_id], |r| r.get(0)).optional().map_err(err)?;
    let all = list_for(conn, room_id)?;
    let open = |id: &str| all.iter().find(|c| c.id == id && c.archived_at.is_none());
    original.as_deref().and_then(open).or_else(|| open(wanted)).or_else(|| all.first())
        .map(|c| c.id.clone())
        .ok_or_else(|| AppError::NotFound("Phòng chưa có kênh nào.".into()))
}
