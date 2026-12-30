//! Ghi tin Bàn tròn: chặn làm việc khi phiên chưa được duyệt và áp trần 2 vòng trao đổi ngang hàng.
use super::{db_err, one_of, read, CrewMessage, LEAD, cap_content};
use crate::auth::random_hex;
use crate::error::AppError;
use rusqlite::{params, Connection};

const MAX_P2P_ROUNDS: i64 = 2;

/// Chuẩn hóa "@marcus" → "Marcus"; tên lạ bị từ chối để không lách được trần 2 vòng.
fn resolve_name(conn: &Connection, session_id: &str, raw: &str) -> Result<String, AppError> {
    let name = raw.trim().trim_start_matches('@').to_lowercase();
    if name == LEAD.to_lowercase() {
        return Ok(LEAD.into());
    }
    read::members(conn, session_id)?.into_iter().map(|m| m.name).find(|n| n.to_lowercase() == name)
        .ok_or_else(|| AppError::BadRequest(format!("Không có thành viên {raw} trong phiên.")))
}

/// Trả về tin đã ghi và cờ `escalated`. Gọi trong `Db::run` nên đếm + ghi không bị chen ngang.
pub fn post_message(conn: &Connection, session_id: &str, from_name: &str, to_name: &str, kind: &str, content: &str, now: i64) -> Result<(CrewMessage, bool), AppError> {
    one_of(kind, &["assign", "handoff", "bugfix", "escalate", "thinking", "done"], "Loại tin")?;
    let status = read::ensure_open(conn, session_id)?;
    // Chỉ người dùng được duyệt: tin làm việc không tự chuyển `proposed` sang `active`.
    if status == "proposed" && matches!(kind, "assign" | "thinking" | "handoff") {
        return Err(AppError::Conflict("Phiên Bàn tròn chưa được người dùng duyệt. Chờ duyệt rồi mới giao việc.".into()));
    }
    let from = resolve_name(conn, session_id, from_name)?;
    let mut to = resolve_name(conn, session_id, to_name)?;
    let (mut kind, mut content, mut round_no, mut escalated) = (kind.to_string(), content.to_string(), 1, false);
    let tx = conn.unchecked_transaction().map_err(db_err)?;
    // Chỉ `bugfix` tính vòng; `handoff` (trả bản sửa) luôn đi thẳng tới người nhận.
    if kind == "bugfix" && from != LEAD && to != LEAD && from != to {
        let count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM crew_messages WHERE session_id = ?1 AND kind = 'bugfix'
             AND ((from_name = ?2 AND to_name = ?3) OR (from_name = ?3 AND to_name = ?2))",
            params![session_id, from, to], |r| r.get(0),
        ).map_err(db_err)?;
        round_no = count + 1;
        if count >= MAX_P2P_ROUNDS {
            content = format!("[Leo thang 2 vòng] {content}");
            (to, kind, escalated) = (LEAD.into(), "escalate".into(), true);
        }
    }
    content = cap_content(content);
    let seq: i64 = tx.query_row("SELECT COALESCE(MAX(seq), 0) + 1 FROM crew_messages WHERE session_id = ?1",
        params![session_id], |r| r.get(0)).map_err(db_err)?;
    let msg = CrewMessage { id: format!("cmsg_{}", random_hex::<8>()?), session_id: session_id.into(), seq,
        from_name: from, to_name: to, kind, round_no, content, created_at: now };
    tx.execute(
        "INSERT INTO crew_messages (id, session_id, seq, from_name, to_name, kind, round_no, content, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![msg.id, msg.session_id, msg.seq, msg.from_name, msg.to_name, msg.kind, msg.round_no, msg.content, msg.created_at],
    ).map_err(db_err)?;
    if msg.kind == "done" && msg.from_name == LEAD {
        tx.execute(
            "UPDATE crew_sessions SET status = 'done', updated_at = ?2 WHERE id = ?1 AND status = 'active' AND mode <> 'factory'",
            params![session_id, now],
        ).map_err(db_err)?;
    }
    tx.commit().map_err(db_err)?;
    Ok((msg, escalated))
}
