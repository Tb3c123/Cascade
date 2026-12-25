//! Chốt thẻ worker còn ghi `running` khi lượt chính đã kết thúc.

use crate::error::AppError;
use rusqlite::{params, Connection};
use serde_json::{json, Value};

const OPEN: &str = "[CASCADE_WORKERS]";
const CLOSE: &str = "[/CASCADE_WORKERS]";
pub const ORPHAN_NOTE: &str = "Phiên chính đã kết thúc trước khi worker báo về.";

/// Chuyển mọi worker `running` sang `cancelled`; trả về số worker đã đổi.
pub fn cancel_running(workers: &mut [Value]) -> usize {
    let mut n = 0;
    for w in workers.iter_mut().filter(|w| w["status"] == "running") {
        w["status"] = json!("cancelled");
        if w["text"].as_str().unwrap_or("").is_empty() {
            w["text"] = json!(ORPHAN_NOTE);
        }
        n += 1;
    }
    n
}

/// Sửa khối worker cuối cùng (khối do Cascade gắn); `None` nếu không có gì để đổi hoặc không đọc được.
fn close_block(content: &str) -> Option<String> {
    let start = content.rfind(OPEN)? + OPEN.len();
    let end = start + content[start..].find(CLOSE)?;
    let mut list: Vec<Value> = serde_json::from_str(&content[start..end]).ok()?;
    (cancel_running(&mut list) > 0).then(|| format!("{}{}{}", &content[..start], json!(list), &content[end..]))
}

/// Gọi lúc khởi động. Trả về số tin nhắn đã sửa; tin đang chạy được giữ nguyên.
pub fn cleanup_stuck_workers(conn: &Connection) -> Result<usize, AppError> {
    let err = |e: rusqlite::Error| AppError::Internal(format!("cleanup stuck workers: {e}"));
    let mut stmt = conn
        .prepare(
            "SELECT id, content FROM messages WHERE role = 'assistant'
             AND status NOT IN ('pending','streaming') AND content LIKE '%\"status\":\"running\"%'",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    let mut fixed = 0;
    for (id, content) in rows {
        if let Some(updated) = close_block(&content) {
            fixed += conn.execute("UPDATE messages SET content = ?2 WHERE id = ?1", params![id, updated]).map_err(err)?;
        }
    }
    Ok(fixed)
}
