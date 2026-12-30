//! Thêm cột còn thiếu cho bảng cũ khi nâng cấp phiên bản.
use crate::error::AppError;
use rusqlite::Connection;

pub(super) fn ensure_column(conn: &Connection, table: &str, column: &str, ty: &str) -> Result<(), AppError> {
    let migrate = || -> rusqlite::Result<()> {
        let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let columns = stmt.query_map([], |r| r.get::<_, String>(1))?;
        for name in columns {
            if name? == column { return Ok(()); }
        }
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {ty}"))
    };
    migrate().map_err(|e| AppError::Internal(format!("migrate {table}.{column}: {e}")))
}

/// Cột thêm sau của các bảng gốc trong `schema.rs`.
pub(super) fn upgrade(conn: &Connection) -> Result<(), AppError> {
    ensure_column(conn, "threads", "parent_thread_id", "TEXT")?;
    ensure_column(conn, "threads", "checkpoint_summary", "TEXT")?;
    ensure_column(conn, "threads", "preferred_model", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "threads", "preferred_effort", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "thread_cli_sessions", "ctx_hash", "TEXT")?;
    ensure_column(conn, "cli_usage_events", "model", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(conn, "thread_cli_sessions", "ctx_turn", "INTEGER")?;
    ensure_column(conn, "thread_cli_sessions", "ctx_tokens", "INTEGER")?;
    ensure_column(conn, "threads", "turn_base_head", "TEXT")?;
    let _ = conn.execute_batch(
        "UPDATE threads SET preferred_model = 'gemini-4-hydrogen', preferred_effort = 'medium' \
         WHERE preferred_model = '' AND preferred_cli IN ('agy', 'auto');",
    );
    Ok(())
}
