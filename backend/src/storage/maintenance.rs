//! Việc dọn sổ lúc khởi động: điền ngữ cảnh cho phiên claude cũ, bỏ dòng sổ trỏ tới phiên không còn trên đĩa.

use super::{inventory, Conversation};
use crate::auth::unix_now;
use crate::config::AppConfig;
use crate::db::Db;
use crate::error::AppError;
use rusqlite::{params, Connection};
use std::collections::HashSet;

pub fn spawn(db: Db, config: AppConfig) {
    tokio::spawn(async move {
        match run(&db, &config).await {
            Ok((filled, pruned)) => tracing::info!("Dọn sổ phiên: điền ngữ cảnh {filled}, bỏ {pruned} dòng cũ"),
            Err(e) => tracing::warn!("Không dọn được sổ phiên: {e}"),
        }
    });
}

pub async fn run(db: &Db, config: &AppConfig) -> Result<(usize, usize), AppError> {
    let started = unix_now();
    let items = inventory::collect(db, config).await?;
    db.run(move |conn| Ok((fill_context(conn, &items)?, prune_ledger(conn, &items, started)?))).await
}

fn map_err(e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("maintenance: {e}"))
}

fn fill_context(conn: &Connection, items: &[Conversation]) -> Result<usize, AppError> {
    let mut n = 0;
    for c in items.iter().filter(|c| c.context_tokens.is_some()) {
        n += conn.execute(
            "UPDATE thread_cli_sessions SET ctx_tokens = ?3 WHERE cli = ?1 AND native_id = ?2 AND ctx_tokens IS NULL",
            params![c.cli, c.native_id, c.context_tokens],
        ).map_err(map_err)?;
    }
    Ok(n)
}

/// CLI không quét ra phiên nào thì bỏ qua: có thể thư mục chưa gắn chứ không phải đã xoá hết.
fn prune_ledger(conn: &Connection, items: &[Conversation], started: i64) -> Result<usize, AppError> {
    let on_disk: HashSet<(&str, &str)> = items.iter().map(|c| (c.cli.as_str(), c.native_id.as_str())).collect();
    let scanned: HashSet<&str> = items.iter().map(|c| c.cli.as_str()).collect();
    let mut stmt = conn.prepare(
        "SELECT l.cli, l.native_id FROM native_session_ledger l WHERE l.created_at < ?1 AND NOT EXISTS
           (SELECT 1 FROM thread_cli_sessions s WHERE s.cli = l.cli AND s.native_id = l.native_id)",
    ).map_err(map_err)?;
    let rows = stmt.query_map(params![started], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(map_err)?;
    let mut n = 0;
    for row in rows.collect::<Result<Vec<_>, _>>().map_err(map_err)? {
        if !scanned.contains(row.0.as_str()) || on_disk.contains(&(row.0.as_str(), row.1.as_str())) { continue; }
        n += conn.execute("DELETE FROM native_session_ledger WHERE cli = ?1 AND native_id = ?2", params![row.0, row.1]).map_err(map_err)?;
    }
    Ok(n)
}
