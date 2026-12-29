//! Các chặng gửi cho giao diện vẽ dải mốc.
use crate::error::AppError;
use crate::history::db_err;
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct ThreadSegment {
    pub id: i64,
    pub start_seq: i64,
    /// `None` = chặng đang mở.
    pub end_seq: Option<i64>,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub cli: Option<String>,
    /// Vì sao chặng này được mở: `first` | `after_revert` | `new_session` | `heavy` | `turns` (`stale`: chỉ còn ở chặng cũ của 0.44).
    pub reason: Option<String>,
    pub title: Option<String>,
    /// Chuỗi JSON `{"files": [...], "commits": [...]}`.
    pub meta_json: Option<String>,
}

/// `max` chặng gần nhất, cũ trước mới sau.
pub fn list_recent(conn: &Connection, thread_id: &str, max: usize) -> Result<Vec<ThreadSegment>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT * FROM (SELECT id, start_seq, end_seq, started_at, ended_at, cli, reason, title, meta_json
           FROM thread_segments WHERE thread_id = ?1 ORDER BY start_seq DESC LIMIT ?2) ORDER BY start_seq",
    ).map_err(db_err)?;
    let rows = stmt.query_map(params![thread_id, max as i64], |r| Ok(ThreadSegment {
        id: r.get(0)?, start_seq: r.get(1)?, end_seq: r.get(2)?, started_at: r.get(3)?, ended_at: r.get(4)?,
        cli: r.get(5)?, reason: r.get(6)?, title: r.get(7)?, meta_json: r.get(8)?,
    })).map_err(db_err)?;
    rows.collect::<Result<_, _>>().map_err(db_err)
}

/// Thứ tự (từ 1) của chặng gần nhất mà `cli` giữ mạch trong chat; `None` nếu chưa có.
pub fn number_of(conn: &Connection, thread_id: &str, cli: &str) -> Result<Option<i64>, AppError> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM thread_segments WHERE thread_id = ?1
           AND start_seq <= (SELECT MAX(start_seq) FROM thread_segments WHERE thread_id = ?1 AND cli = ?2)",
        params![thread_id, cli], |r| r.get(0),
    ).map_err(db_err)?;
    Ok((n > 0).then_some(n))
}
