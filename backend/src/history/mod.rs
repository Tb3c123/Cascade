//! Kho lịch sử chat 0 token: chỉ mục FTS5 của tin nhắn và mục lục chặng, không gọi model.
pub mod access;
pub mod backfill;
pub mod index;
pub mod normalize;
pub mod read;
pub mod routes;
pub mod search;
pub mod segments;

use crate::error::AppError;
use rusqlite::{Connection, OpenFlags};
use std::{path::Path, time::Duration};

pub(crate) fn db_err(e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("history: {e}"))
}

/// Kết nối chỉ đọc riêng, để truy vấn dài không giữ khóa của kết nối chính.
pub fn open_ro(path: &Path) -> Result<Connection, AppError> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(db_err)?;
    conn.busy_timeout(Duration::from_secs(3)).map_err(db_err)?;
    Ok(conn)
}

/// Làm trọn hoặc không làm gì. Dùng SAVEPOINT nên lồng được trong transaction có sẵn.
pub fn atomic<T>(conn: &Connection, f: impl FnOnce() -> Result<T, AppError>) -> Result<T, AppError> {
    conn.execute_batch("SAVEPOINT history_tx").map_err(db_err)?;
    let done = f().and_then(|v| conn.execute_batch("RELEASE history_tx").map(|()| v).map_err(db_err));
    if done.is_err() {
        let _ = conn.execute_batch("ROLLBACK TO history_tx; RELEASE history_tx");
    }
    done
}

/// Tin của người dùng vừa ghi. Lỗi ở kho lịch sử không được làm hỏng lượt chat; tin sót do backfill nhặt lại.
pub fn on_user_message(conn: &Connection, thread_id: &str, message_id: &str, seq: i64, now: i64) {
    if let Err(e) = index::index_message(conn, message_id).and_then(|_| segments::begin_turn(conn, thread_id, seq, now)) {
        tracing::warn!("Không ghi được lịch sử của tin {message_id}: {e}");
    }
}

/// Câu trả lời đã chốt nội dung.
pub fn on_reply(conn: &Connection, message_id: &str) {
    if let Err(e) = index::index_message(conn, message_id) {
        tracing::warn!("Không ghi được chỉ mục của tin {message_id}: {e}");
    }
}
