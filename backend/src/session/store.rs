//! Ghi mã phiên ngay khi CLI trả về, đánh dấu ngữ cảnh đã gửi, bỏ liên kết tới hội thoại đã mất.

use crate::config::AppConfig;
use crate::db::cli_session_repo::CliSessionRow;
use crate::db::{ledger_repo, Db};
use crate::error::AppError;
use rusqlite::{params, Connection};

pub const LOST_NOTE: &str = "⚠️ Hội thoại agy cũ không còn, Cascade đã mở hội thoại mới kèm tóm tắt gần nhất.\n\n";

/// Lưu mã ngay đầu lượt: khởi động lại hay đổi CLI giữa chừng vẫn nối đúng. Không tính là một lượt.
/// Thay bằng mã khác thì mọi số đếm về 0. `last_message_seq` để trống: lượt hỏng giữa chừng thì lần sau gửi lại đủ tin.
pub fn bind(conn: &Connection, thread_id: &str, cli: &str, native_id: &str, seq: i64, now: i64) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO thread_cli_sessions
         (thread_id, cli, native_id, created_by_app, last_message_seq, turn_count, est_bytes, updated_at)
         VALUES (?1, ?2, ?3, 1, ?4, 0, 0, ?5)
         ON CONFLICT(thread_id, cli) DO UPDATE SET native_id = excluded.native_id, updated_at = excluded.updated_at,
           ctx_tokens = CASE WHEN native_id = excluded.native_id THEN ctx_tokens END,
           ctx_turn = CASE WHEN native_id = excluded.native_id THEN ctx_turn ELSE 0 END,
           ctx_hash = CASE WHEN native_id = excluded.native_id THEN ctx_hash END,
           est_bytes = CASE WHEN native_id = excluded.native_id THEN est_bytes ELSE 0 END,
           last_message_seq = CASE WHEN native_id = excluded.native_id THEN last_message_seq END,
           turn_count = CASE WHEN native_id = excluded.native_id THEN turn_count ELSE 0 END",
        params![thread_id, cli, native_id, seq, now],
    ).map_err(|e| AppError::Internal(format!("bind session: {e}")))?;
    ledger_repo::record(conn, thread_id, cli)
}

pub fn mark_context(conn: &Connection, thread_id: &str, cli: &str, hash: &str) -> Result<(), AppError> {
    conn.execute(
        "UPDATE thread_cli_sessions SET ctx_hash = ?3, ctx_turn = turn_count WHERE thread_id = ?1 AND cli = ?2",
        params![thread_id, cli, hash],
    ).map_err(|e| AppError::Internal(format!("mark context: {e}")))?;
    Ok(())
}

/// Không đo được thì giữ số cũ của phiên.
pub fn record_context_size(conn: &Connection, thread_id: &str, cli: &str, tokens: Option<i64>) -> Result<(), AppError> {
    let Some(n) = tokens else { return Ok(()) };
    conn.execute("UPDATE thread_cli_sessions SET ctx_tokens = ?3 WHERE thread_id = ?1 AND cli = ?2", params![thread_id, cli, n])
        .map_err(|e| AppError::Internal(format!("record context size: {e}")))?;
    Ok(())
}

/// Chỉ kết luận "mất" khi đọc được thư mục hội thoại mà không có tệp nào mang mã đó.
fn agy_missing(config: &AppConfig, native_id: &str) -> bool {
    let dir = crate::storage::agy_home(config).join("conversations");
    dir.is_dir() && ["db", "pb"].iter().all(|ext| !dir.join(format!("{native_id}.{ext}")).exists())
}

/// Gỡ liên kết agy trỏ tới hội thoại đã mất; `true` nếu có gỡ, để báo người dùng.
pub async fn drop_lost(db: &Db, config: &AppConfig, cli: &str, sessions: &mut Vec<CliSessionRow>) -> bool {
    if cli != "agy" { return false; }
    let Some(at) = sessions.iter().position(|s| s.cli == cli && agy_missing(config, &s.native_id)) else { return false };
    let lost = sessions.remove(at);
    db.run(move |conn| ledger_repo::forget(conn, &lost.cli, &lost.native_id)).await.is_ok()
}
