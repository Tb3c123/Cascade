//! Phòng của máy khác mà Cascade này đã tham gia (phía Member).
use super::{err, list, JoinedRoom};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};

const COLS: &str = "id, host_url, room_id, room_name, member_id, peer_token, display_name, \
    device_label, local_workspace_id, joined_at";

/// Tham gia lại cùng phòng thì thay bản ghi cũ.
pub fn save(conn: &Connection, j: &JoinedRoom) -> Result<(), AppError> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    tx.execute(
        "DELETE FROM team_joined_rooms WHERE host_url = ?1 AND room_id = ?2",
        [&j.host_url, &j.room_id],
    )
    .map_err(err)?;
    tx.execute(
        &format!("INSERT INTO team_joined_rooms ({COLS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)"),
        params![j.id, j.host_url, j.room_id, j.room_name, j.member_id, j.peer_token,
            j.display_name, j.device_label, j.local_workspace_id, j.joined_at],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}

pub fn list_all(conn: &Connection) -> Result<Vec<JoinedRoom>, AppError> {
    let sql = format!("SELECT {COLS} FROM team_joined_rooms ORDER BY joined_at DESC");
    list(conn, &sql, [], |r| {
        Ok(JoinedRoom {
            id: r.get(0)?, host_url: r.get(1)?, room_id: r.get(2)?, room_name: r.get(3)?,
            member_id: r.get(4)?, peer_token: r.get(5)?, display_name: r.get(6)?,
            device_label: r.get(7)?, local_workspace_id: r.get(8)?, joined_at: r.get(9)?,
        })
    })
}

/// Đổi thư mục mặc định, giữ nguyên `id` và các mốc đã đọc.
pub fn set_workspace(conn: &Connection, host_url: &str, room_id: &str, workspace_id: Option<&str>) -> Result<(), AppError> {
    let sql = "UPDATE team_joined_rooms SET local_workspace_id = ?3 WHERE host_url = ?1 AND room_id = ?2";
    conn.execute(sql, params![host_url, room_id, workspace_id]).map_err(err)?;
    Ok(())
}

/// Mốc tin chat cuối đã kéo về của phòng này.
pub fn last_seen_seq(conn: &Connection, id: &str) -> Result<i64, AppError> {
    conn.query_row("SELECT last_seen_seq FROM team_joined_rooms WHERE id = ?1", [id], |r| r.get(0)).map_err(err)
}

pub fn set_last_seen_seq(conn: &Connection, id: &str, seq: i64) -> Result<(), AppError> {
    conn.execute("UPDATE team_joined_rooms SET last_seen_seq = ?2 WHERE id = ?1", params![id, seq]).map_err(err)?;
    Ok(())
}

/// Mốc bắt đầu báo chuông; chưa có thì lấy `latest` là tin mới nhất Host đang giữ.
pub fn notify_from(conn: &Connection, id: &str, latest: i64) -> Result<i64, AppError> {
    let sql = "UPDATE team_joined_rooms SET notify_from_seq = COALESCE(notify_from_seq, ?2) WHERE id = ?1 RETURNING notify_from_seq";
    conn.query_row(sql, params![id, latest], |r| r.get(0)).map_err(err)
}

/// Rời phòng: dọn luôn map dự án và nhãn nhóm. Tham gia lại (`save`) thì vẫn giữ.
pub fn delete(conn: &Connection, id: &str) -> Result<bool, AppError> {
    let sql = "SELECT host_url, room_id FROM team_joined_rooms WHERE id = ?1";
    let found = conn.query_row(sql, [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).optional().map_err(err)?;
    if let Some((host_url, room_id)) = found {
        super::local::forget_room(conn, &host_url, &room_id)?;
        // Issue chưa Done của phòng đã rời: tính hạn dọn chat từ lúc này.
        super::issue_threads::mark_room_done(conn, &host_url, &room_id, crate::auth::unix_now())?;
        super::notifications::delete_for_room(conn, &host_url, &room_id)?;
    }
    Ok(conn.execute("DELETE FROM team_joined_rooms WHERE id = ?1", [id]).map_err(err)? > 0)
}
