//! Báo cáo HTML đã làm sạch, lưu bền trên Host.
use super::super::err;
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};

pub struct NewArtifact<'a> {
    pub id: &'a str,
    pub room_id: &'a str,
    pub issue_id: &'a str,
    pub run_id: &'a str,
    pub title: &'a str,
    pub html: &'a str,
}

pub fn insert(conn: &Connection, a: &NewArtifact<'_>, now: i64) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO team_artifacts (id, room_id, issue_id, run_id, title, html, created_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![a.id, a.room_id, a.issue_id, a.run_id, a.title, a.html, now],
    )
    .map_err(err)?;
    Ok(())
}

pub fn html(conn: &Connection, room_id: &str, id: &str) -> Result<String, AppError> {
    let sql = "SELECT html FROM team_artifacts WHERE room_id = ?1 AND id = ?2";
    conn.query_row(sql, [room_id, id], |r| r.get(0))
        .optional()
        .map_err(err)?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy báo cáo.".into()))
}
