//! SQLite repository for brute-force login attempt tracking.

use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};

#[derive(Clone, Debug)]
pub struct AttemptRow {
    pub failures: i64,
    pub window_started_at: i64,
    pub locked_until: Option<i64>,
}

fn map_err(ctx: &str, e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("{ctx}: {e}"))
}

pub fn get_attempt(conn: &Connection, scope: &str) -> Result<Option<AttemptRow>, AppError> {
    conn.query_row(
        "SELECT failures, window_started_at, locked_until FROM login_attempts WHERE scope = ?1",
        params![scope],
        |r| Ok(AttemptRow { failures: r.get(0)?, window_started_at: r.get(1)?, locked_until: r.get(2)? }),
    )
    .optional()
    .map_err(|e| map_err("get_attempt", e))
}

pub fn upsert_attempt(
    conn: &Connection,
    scope: &str,
    failures: i64,
    window_started_at: i64,
    locked_until: Option<i64>,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO login_attempts (scope, failures, window_started_at, locked_until)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(scope) DO UPDATE SET
           failures = excluded.failures,
           window_started_at = excluded.window_started_at,
           locked_until = excluded.locked_until",
        params![scope, failures, window_started_at, locked_until],
    )
    .map_err(|e| map_err("upsert_attempt", e))?;
    Ok(())
}

pub fn clear_attempt(conn: &Connection, scope: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM login_attempts WHERE scope = ?1", params![scope])
        .map_err(|e| map_err("clear_attempt", e))?;
    Ok(())
}
