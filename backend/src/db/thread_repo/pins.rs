//! Ghim đồng bộ giữa các thiết bị. Không đụng `updated_at` để không đảo thứ tự danh sách.
use super::map_err;
use crate::error::AppError;
use rusqlite::{params, Connection};

pub fn set_pinned(conn: &Connection, id: &str, pinned: bool, now: i64) -> Result<usize, AppError> {
    conn.execute(
        "UPDATE threads SET pinned_at = ?2, pin_changed_at = ?3 WHERE id = ?1",
        params![id, pinned.then_some(now), now],
    )
    .map_err(|e| map_err("set_pinned", e))
}

/// Ghim cũ từ trình duyệt: chỉ áp cho thread chưa từng đổi ghim, để không làm sống lại ghim đã bỏ.
pub fn import_pin(conn: &Connection, id: &str, now: i64) -> Result<usize, AppError> {
    conn.execute(
        "UPDATE threads SET pinned_at = ?2, pin_changed_at = ?2 WHERE id = ?1 AND pin_changed_at IS NULL",
        params![id, now],
    )
    .map_err(|e| map_err("import_pin", e))
}

/// Tạo chat tiếp nối: ghim đi theo chat mới.
pub fn transfer_pin(conn: &Connection, from: &str, to: &str, now: i64) -> Result<(), AppError> {
    let moved = conn
        .execute(
            "UPDATE threads SET pinned_at = (SELECT pinned_at FROM threads WHERE id = ?1), pin_changed_at = ?3
             WHERE id = ?2 AND (SELECT pinned_at FROM threads WHERE id = ?1) IS NOT NULL",
            params![from, to, now],
        )
        .map_err(|e| map_err("transfer_pin", e))?;
    if moved > 0 {
        set_pinned(conn, from, false, now)?;
    }
    Ok(())
}
