//! Chốt thẻ worker còn ghi `running` khi lượt chính đã kết thúc.

use crate::error::AppError;
use crate::runner::workers::close_timing;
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
        let last = w["last_event_at"].as_i64().or(w["started_at"].as_i64());
        close_timing(w, last);
        if w["text"].as_str().unwrap_or("").is_empty() {
            w["text"] = json!(ORPHAN_NOTE);
        }
        n += 1;
    }
    n
}

/// Khối `[CASCADE_WORKERS]` để ghi vào tin nhắn. Thẻ mở/đóng nằm trong chuỗi JSON được viết bằng
/// escape tương đương (`\/`, `\u005d`): giải mã ra nguyên văn nhưng không bị nhận nhầm là thẻ của khối.
pub fn format_workers_block(workers: &[Value]) -> String {
    let json = Value::from(workers.to_vec()).to_string()
        .replace(OPEN, r"[CASCADE_WORKERS\u005d")
        .replace(CLOSE, r"[\/CASCADE_WORKERS]");
    format!("{OPEN}{json}{CLOSE}")
}

/// Sửa khối worker cuối cùng (khối do Cascade gắn); `None` nếu không có gì để đổi hoặc không đọc được.
fn close_block(content: &str) -> Option<String> {
    let block = content.rfind(OPEN)?;
    let start = block + OPEN.len();
    let end = start + content[start..].find(CLOSE)?;
    let mut list: Vec<Value> = serde_json::from_str(&content[start..end]).ok()?;
    (cancel_running(&mut list) > 0).then(|| format!("{}{}{}", &content[..block], format_workers_block(&list), &content[end + CLOSE.len()..]))
}

/// Gọi lúc khởi động: không còn worker nào sống nên ghế Bàn tròn `working` về `standby`.
pub fn reset_working_seats(conn: &Connection) -> Result<usize, AppError> {
    conn.execute("UPDATE crew_members SET state = 'standby' WHERE state = 'working'", [])
        .map_err(|e| AppError::Internal(format!("reset crew seats: {e}")))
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
