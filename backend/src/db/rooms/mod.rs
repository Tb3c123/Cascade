//! Kho dữ liệu Teams Room: phòng và kênh; các phần khác ở module con.
pub mod attachments;
pub mod joined;
pub mod local;
pub mod members;
pub mod messages;
mod models;
pub mod projects;
pub mod work;

pub use models::{AttachmentMeta, Channel, JoinedRoom, Member, Message, Room};

use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};

pub(crate) fn err(e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("kho phòng nhóm: {e}"))
}

pub(crate) fn list<T>(
    conn: &Connection,
    sql: &str,
    args: impl rusqlite::Params,
    map: fn(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>, AppError> {
    let mut stmt = conn.prepare(sql).map_err(err)?;
    let rows = stmt.query_map(args, map).map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<T>>>().map_err(err)
}

const ROOM_COLS: &str = "id, name, workspace_id, host_name, invite_code, invite_expires_at, created_at, \
    git_repo_url, git_base_branch, git_push_mode";

fn room_row(r: &Row<'_>) -> rusqlite::Result<Room> {
    Ok(Room {
        id: r.get(0)?, name: r.get(1)?, workspace_id: r.get(2)?, host_name: r.get(3)?,
        invite_code: r.get(4)?, invite_expires_at: r.get(5)?, created_at: r.get(6)?,
        git_repo_url: r.get(7)?, git_base_branch: r.get(8)?, git_push_mode: r.get(9)?,
    })
}

/// Ba chữ cái đầu của tên phòng, viết hoa; không có chữ nào thì `TSK`.
fn issue_prefix(name: &str) -> String {
    let p: String = name.chars().filter(|c| c.is_alphabetic()).take(3).flat_map(char::to_uppercase).take(3).collect();
    if p.is_empty() { "TSK".into() } else { p }
}

pub fn insert_room(conn: &Connection, room: &Room) -> Result<(), AppError> {
    conn.execute(
        &format!("INSERT INTO team_rooms ({ROOM_COLS}, issue_prefix) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)"),
        params![room.id, room.name, room.workspace_id, room.host_name, room.invite_code,
            room.invite_expires_at, room.created_at, room.git_repo_url, room.git_base_branch,
            room.git_push_mode, issue_prefix(&room.name)],
    )
    .map_err(err)?;
    Ok(())
}

pub fn get_room(conn: &Connection, id: &str) -> Result<Room, AppError> {
    conn.query_row(&format!("SELECT {ROOM_COLS} FROM team_rooms WHERE id = ?1"), [id], room_row)
        .optional()
        .map_err(err)?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy phòng.".into()))
}

pub fn list_rooms(conn: &Connection) -> Result<Vec<Room>, AppError> {
    let sql = format!("SELECT {ROOM_COLS} FROM team_rooms ORDER BY created_at DESC");
    list(conn, &sql, [], room_row)
}

pub fn delete_room(conn: &Connection, id: &str) -> Result<bool, AppError> {
    // Hai bảng cấu hình cục bộ không có khóa ngoại nên phải dọn tay.
    for sql in ["DELETE FROM team_local_agents WHERE room_ref = ?1", "DELETE FROM team_local_runs WHERE room_ref = ?1"] {
        conn.execute(sql, [id]).map_err(err)?;
    }
    local::forget_room(conn, "", id)?;
    Ok(conn.execute("DELETE FROM team_rooms WHERE id = ?1", [id]).map_err(err)? > 0)
}

pub fn set_invite(conn: &Connection, id: &str, code: &str, expires_at: i64) -> Result<bool, AppError> {
    let n = conn
        .execute(
            "UPDATE team_rooms SET invite_code = ?2, invite_expires_at = ?3 WHERE id = ?1",
            params![id, code, expires_at],
        )
        .map_err(err)?;
    Ok(n > 0)
}

pub fn set_git(conn: &Connection, id: &str, url: &str, base: &str, mode: &str) -> Result<(), AppError> {
    let sql = "UPDATE team_rooms SET git_repo_url = ?2, git_base_branch = ?3, git_push_mode = ?4 WHERE id = ?1";
    conn.execute(sql, params![id, url, base, mode]).map_err(err)?;
    Ok(())
}

pub fn insert_channel(conn: &Connection, c: &Channel) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO team_channels (id, room_id, name, created_at) VALUES (?1,?2,?3,?4)",
        params![c.id, c.room_id, c.name, c.created_at],
    )
    .map_err(err)?;
    Ok(())
}

pub fn list_channels(conn: &Connection, room_id: &str) -> Result<Vec<Channel>, AppError> {
    let sql = "SELECT id, room_id, name, created_at FROM team_channels WHERE room_id = ?1 ORDER BY created_at, rowid";
    list(conn, sql, [room_id], |r| {
        Ok(Channel { id: r.get(0)?, room_id: r.get(1)?, name: r.get(2)?, created_at: r.get(3)? })
    })
}
