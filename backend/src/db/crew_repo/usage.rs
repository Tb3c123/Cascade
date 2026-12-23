//! Bộ đếm usage của một phiên Bàn tròn, cộng từ `cli_usage_events` theo Thread.
use super::db_err;
use crate::error::AppError;
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Serialize)]
pub struct CrewCliUsage {
    pub cli: String,
    pub runs: i64,
    pub tokens: i64,
    pub cost_usd: f64,
}

#[derive(Default, Serialize)]
pub struct CrewUsage {
    pub runs: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cost_usd: f64,
    pub by_cli: Vec<CrewCliUsage>,
}

/// Chỉ tính lượt thuộc Thread và được ghi từ `since` (lúc tạo phiên) trở đi.
pub(super) fn for_session(conn: &Connection, thread_id: &str, since: i64) -> Result<CrewUsage, AppError> {
    let mut stmt = conn.prepare(
        "SELECT u.cli, COUNT(*), COALESCE(SUM(u.input_tokens), 0), COALESCE(SUM(u.output_tokens), 0),
                COALESCE(SUM(u.cost_micro_usd), 0)
         FROM cli_usage_events u JOIN messages m ON m.id = u.message_id
         WHERE m.thread_id = ?1 AND u.observed_at >= ?2 GROUP BY u.cli
         ORDER BY (COALESCE(SUM(u.input_tokens),0)+COALESCE(SUM(u.output_tokens),0)) DESC, COUNT(*) DESC",
    ).map_err(db_err)?;
    let rows = stmt.query_map(params![thread_id, since], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)?))
    }).map_err(db_err)?;
    let mut total = CrewUsage::default();
    let mut total_micro = 0;
    for row in rows {
        let (cli, runs, input, output, micro) = row.map_err(db_err)?;
        total.runs += runs;
        total.input_tokens += input;
        total.output_tokens += output;
        total_micro += micro;
        total.by_cli.push(CrewCliUsage { cli, runs, tokens: input + output, cost_usd: micro as f64 / 1_000_000.0 });
    }
    // Cộng ở đơn vị micro rồi mới chia để tổng không lệch do số thực.
    total.cost_usd = total_micro as f64 / 1_000_000.0;
    Ok(total)
}
