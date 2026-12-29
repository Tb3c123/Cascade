//! Mục lục chặng của một chat. Chặng = đoạn chat nằm trong một mạch ngữ cảnh CLI; mỗi chat có nhiều nhất một chặng mở.
mod list;
mod outline;
pub use list::{list_recent, number_of, ThreadSegment};
pub use outline::{outline, record_changes, Outline};

use super::{atomic, db_err, normalize};
use crate::error::AppError;
use crate::session::legacy::REQUEST_PREFIX;
use rusqlite::{params, Connection, OptionalExtension};

const TITLE_CHARS: usize = 120;
/// Tin do hệ thống gửi, không phải câu hỏi của người dùng.
const NOISE: [&str; 3] = [REQUEST_PREFIX, "[Dispatch", "[Lịch chạy"];

pub fn is_noise(content: &str) -> bool {
    NOISE.iter().any(|p| content.trim_start().starts_with(p))
}

struct Open { id: i64, start_seq: i64, cli: Option<String>, native_id: Option<String> }

fn open_segment(conn: &Connection, thread_id: &str) -> Result<Option<Open>, AppError> {
    conn.query_row(
        "SELECT id, start_seq, cli, native_id FROM thread_segments WHERE thread_id = ?1 AND end_seq IS NULL ORDER BY start_seq DESC LIMIT 1",
        [thread_id], |r| Ok(Open { id: r.get(0)?, start_seq: r.get(1)?, cli: r.get(2)?, native_id: r.get(3)? }),
    ).optional().map_err(db_err)
}

/// Mở chặng nếu chat chưa có. Chặng đầu phủ cả tin có từ trước khi nâng cấp và tính từ lúc tạo chat.
pub fn begin_turn(conn: &Connection, thread_id: &str, user_seq: i64, now: i64) -> Result<(), AppError> {
    if open_segment(conn, thread_id)?.is_none() {
        let first = conn.execute(
            "INSERT INTO thread_segments (thread_id, start_seq, started_at, reason)
             SELECT id, COALESCE((SELECT MIN(seq) FROM messages WHERE thread_id = ?1), ?2), created_at, 'first' FROM threads
             WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM thread_segments WHERE thread_id = ?1)",
            params![thread_id, user_seq],
        ).map_err(db_err)?;
        if first == 0 { insert(conn, thread_id, user_seq, "after_revert", now)?; }
    }
    refresh_title(conn, thread_id)
}

fn insert(conn: &Connection, thread_id: &str, seq: i64, reason: &str, now: i64) -> Result<(), AppError> {
    conn.execute("INSERT INTO thread_segments (thread_id, start_seq, started_at, reason) VALUES (?1, ?2, ?3, ?4)",
        params![thread_id, seq, now, reason]).map_err(db_err)?;
    Ok(())
}

/// Đóng chặng đang mở ngay trước `seq` và mở chặng mới từ đó.
pub fn rotate(conn: &Connection, thread_id: &str, seq: i64, reason: &str, now: i64) -> Result<(), AppError> {
    atomic(conn, || {
        conn.execute("UPDATE thread_segments SET end_seq = ?2 - 1, ended_at = ?3 WHERE thread_id = ?1 AND end_seq IS NULL",
            params![thread_id, seq, now]).map_err(db_err)?;
        insert(conn, thread_id, seq, reason, now)?;
        refresh_title(conn, thread_id)
    })
}

/// CLI vừa báo mã phiên cho lượt có tin người dùng ở `seq`. Cùng CLI mà phải mở phiên mới (`fresh`)
/// nghĩa là mạch ngữ cảnh đã đứt, nên sang chặng mới. Đổi qua lại giữa các CLI thì không.
pub fn note_session(
    conn: &Connection, thread_id: &str, cli: &str, native_id: &str, seq: i64, fresh: bool, now: i64,
) -> Result<(), AppError> {
    let Some(open) = open_segment(conn, thread_id)? else { return Ok(()) };
    let same_cli = open.cli.as_deref() == Some(cli);
    let replaced = same_cli && open.native_id.as_deref().is_some_and(|old| old != native_id);
    if fresh && replaced && seq > open.start_seq { rotate(conn, thread_id, seq, "new_session", now)?; }
    if same_cli || open.native_id.is_none() {
        conn.execute("UPDATE thread_segments SET cli = ?2, native_id = ?3 WHERE thread_id = ?1 AND end_seq IS NULL",
            params![thread_id, cli, native_id]).map_err(db_err)?;
    }
    Ok(())
}

/// Cascade chủ động bỏ phiên `old` của `cli` và đã nhận mã `new`: luôn sang chặng mới, kể cả khi chặng đang ghi tên CLI khác.
/// Chặng vừa đóng ghi lại phiên bị thay; `reason` nằm ở chặng mới, như mọi chặng khác.
pub fn note_rotation(
    conn: &Connection, thread_id: &str, cli: &str, (old, new): (&str, &str), seq: i64, reason: &str, now: i64,
) -> Result<(), AppError> {
    let Some(open) = open_segment(conn, thread_id)? else { return Ok(()) };
    let set = |native_id: &str| conn.execute("UPDATE thread_segments SET cli = ?2, native_id = ?3 WHERE thread_id = ?1 AND end_seq IS NULL",
        params![thread_id, cli, native_id]).map_err(db_err);
    atomic(conn, || {
        if seq > open.start_seq {
            set(old)?;
            rotate(conn, thread_id, seq, reason, now)?;
        }
        set(new).map(|_| ())
    })
}

/// Bỏ các chặng bắt đầu từ `seq`, mở lại chặng chứa mốc đó. Gọi sau khi đã xóa tin.
pub fn revert(conn: &Connection, thread_id: &str, seq: i64, reset_sessions: bool) -> Result<(), AppError> {
    conn.execute("DELETE FROM thread_segments WHERE thread_id = ?1 AND start_seq >= ?2", params![thread_id, seq]).map_err(db_err)?;
    conn.execute("UPDATE thread_segments SET end_seq = NULL, ended_at = NULL WHERE thread_id = ?1 AND end_seq >= ?2",
        params![thread_id, seq]).map_err(db_err)?;
    // Phiên CLI bị gỡ theo Revert: phiên mở sau đó vẫn thuộc chặng này, không tính là đứt mạch.
    conn.execute("UPDATE thread_segments SET title = NULL, cli = CASE WHEN ?2 THEN NULL ELSE cli END,
           native_id = CASE WHEN ?2 THEN NULL ELSE native_id END WHERE thread_id = ?1 AND end_seq IS NULL",
        params![thread_id, reset_sessions]).map_err(db_err)?;
    refresh_title(conn, thread_id)
}

/// Câu hỏi chính = tin đầu tiên của người dùng trong chặng mà không phải tin hệ thống.
fn refresh_title(conn: &Connection, thread_id: &str) -> Result<(), AppError> {
    let Some(open) = open_segment(conn, thread_id)? else { return Ok(()) };
    let mut stmt = conn.prepare(
        "SELECT m.content FROM messages m WHERE m.thread_id = ?1 AND m.seq >= ?2 AND m.role = 'user'
           AND EXISTS (SELECT 1 FROM thread_segments WHERE id = ?3 AND title IS NULL) ORDER BY m.seq LIMIT 50",
    ).map_err(db_err)?;
    let mut rows = stmt.query(params![thread_id, open.start_seq, open.id]).map_err(db_err)?;
    while let Some(row) = rows.next().map_err(db_err)? {
        let content: String = row.get(0).map_err(db_err)?;
        let title = one_line(&normalize::clean(&content), TITLE_CHARS);
        if title.is_empty() || is_noise(&content) { continue; }
        conn.execute("UPDATE thread_segments SET title = ?2 WHERE id = ?1", params![open.id, title]).map_err(db_err)?;
        break;
    }
    Ok(())
}

pub fn one_line(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max { return flat; }
    flat.chars().take(max.saturating_sub(1)).chain(['…']).collect()
}
