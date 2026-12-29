//! Phần DB của worker dọn phiên: thread liên quan, kiểm lại điều kiện và đánh dấu trong một giao dịch.
use super::lifecycle::deadline;
use crate::db::{cli_session_repo, lifecycle_repo};
use crate::error::AppError;
use rusqlite::{params, Connection};

fn err(e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("lifecycle claim: {e}"))
}

/// Còn thuộc diện worker xét và đã quá hạn; trả mốc hết hạn.
pub(super) fn due_at(row: &lifecycle_repo::Lifecycle, now: i64) -> Option<i64> {
    let due = deadline(row)?;
    (matches!(row.state.as_str(), "active" | "deleting") && due <= now).then_some(due)
}

/// Mọi thread đang gắn hoặc từng tạo ra phiên.
pub(super) fn threads_of(conn: &Connection, cli: &str, id: &str) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT thread_id FROM thread_cli_sessions WHERE cli = ?1 AND native_id = ?2
         UNION SELECT thread_id FROM native_session_ledger WHERE cli = ?1 AND native_id = ?2 AND thread_id IS NOT NULL
         UNION SELECT thread_id FROM native_session_lifecycle WHERE cli = ?1 AND native_id = ?2 AND thread_id IS NOT NULL",
    ).map_err(err)?;
    let rows = stmt.query_map(params![cli, id], |r| r.get(0)).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Kiểm lại dòng vòng đời, lượt đang chạy, ghim và TTL. `mark`: đánh dấu `deleting` rồi gỡ liên kết
/// trong cùng giao dịch. `false` = giữ nguyên phiên.
pub(super) fn claim(conn: &Connection, cli: &str, id: &str, locked: &[String], now: i64, mark: bool) -> Result<bool, AppError> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let rows = lifecycle_repo::all(&tx)?;
    let Some(row) = rows.get(&(cli.to_string(), id.to_string())).filter(|r| due_at(r, now).is_some()) else {
        return Ok(false);
    };
    // Thread mới xuất hiện sau khi lấy khóa thì để vòng sau.
    for thread in threads_of(&tx, cli, id)? {
        if !locked.contains(&thread) || cli_session_repo::has_active_run(&tx, &thread)? {
            return Ok(false);
        }
        let pinned: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM threads WHERE id = ?1 AND pinned_at IS NOT NULL)", [&thread], |r| r.get(0),
        ).map_err(err)?;
        // Ghim chat không giữ phiên worker phụ, giống API xem trước.
        if pinned && row.kind != "worker" {
            return Ok(false);
        }
        // Kế hoạch còn chờ duyệt thì giữ phiên để chạy tiếp được.
        let waiting = "SELECT EXISTS(SELECT 1 FROM team_peer_pings WHERE plan_thread_id = ?1 AND hold = 'plan_ready')";
        if tx.query_row(waiting, [&thread], |r| r.get::<_, bool>(0)).map_err(err)? {
            return Ok(false);
        }
    }
    if mark {
        lifecycle_repo::set_state(&tx, cli, id, "deleting")?;
        tx.execute("DELETE FROM thread_cli_sessions WHERE cli = ?1 AND native_id = ?2", params![cli, id]).map_err(err)?;
        tx.commit().map_err(err)?;
    }
    Ok(true)
}
