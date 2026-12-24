//! SQLite repository for CLI quota snapshots, cooldown windows, and token/cost logs.

use crate::auth::random_hex;
use crate::error::AppError;
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct QuotaSnapshotRow {
    pub cli: String,
    pub observed_at: Option<i64>,
    pub cooldown_until: Option<i64>,
    pub source: Option<String>,
    pub payload_json: Option<String>,
}

fn map_err(ctx: &str, e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("{ctx}: {e}"))
}

pub fn get_quota_snapshots(conn: &Connection) -> Result<Vec<QuotaSnapshotRow>, AppError> {
    let mut stmt = conn
        .prepare("SELECT cli, observed_at, cooldown_until, source, payload_json FROM quota_snapshots")
        .map_err(|e| map_err("prepare get_quota_snapshots", e))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(QuotaSnapshotRow {
                cli: r.get(0)?,
                observed_at: r.get(1)?,
                cooldown_until: r.get(2)?,
                source: r.get(3)?,
                payload_json: r.get(4)?,
            })
        })
        .map_err(|e| map_err("query get_quota_snapshots", e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| map_err("collect get_quota_snapshots", e))
}

pub fn upsert_quota_snapshot(
    conn: &Connection,
    cli: &str,
    observed_at: i64,
    source: &str,
    payload_json: &str,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO quota_snapshots (cli, observed_at, source, payload_json)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(cli) DO UPDATE SET
           observed_at = excluded.observed_at,
           source = excluded.source,
           payload_json = excluded.payload_json",
        params![cli, observed_at, source, payload_json],
    )
    .map_err(|e| map_err("upsert_quota_snapshot", e))?;
    Ok(())
}

pub fn set_cli_cooldown(conn: &Connection, cli: &str, until: Option<i64>) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO quota_snapshots (cli, cooldown_until) VALUES (?1, ?2)
         ON CONFLICT(cli) DO UPDATE SET cooldown_until = excluded.cooldown_until",
        params![cli, until],
    )
    .map_err(|e| map_err("set_cli_cooldown", e))?;
    Ok(())
}

pub struct UsageEventInput<'a> {
    pub cli: &'a str,
    pub model: &'a str,
    pub source: &'a str,
    pub source_key: &'a str,
    pub message_id: Option<&'a str>,
    pub observed_at: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cost_micro_usd: i64,
}

/// Model gần nhất mà từng CLI đã dùng trong một thread, bỏ qua lượt của worker ngầm (`…:w-<số>`).
pub fn latest_models(conn: &Connection, thread_id: &str) -> Result<std::collections::HashMap<String, String>, AppError> {
    let err = |e: rusqlite::Error| AppError::Internal(format!("latest_models: {e}"));
    let mut stmt = conn.prepare(
        "SELECT u.cli, u.model FROM cli_usage_events u JOIN messages m ON m.id = u.message_id
         WHERE m.thread_id = ?1 AND u.model <> '' AND u.source_key NOT LIKE '%:w-%' ORDER BY m.seq, u.observed_at",
    ).map_err(err)?;
    let rows = stmt.query_map([thread_id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

#[derive(Clone, Debug, Serialize)]
pub struct UsageBucket {
    pub cli: String,
    pub model: String,
    pub runs: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cost_micro_usd: i64,
}

pub fn record_usage_event(conn: &Connection, u: &UsageEventInput<'_>) -> Result<(), AppError> {
    let id = format!("usg_{}", random_hex::<8>()?);
    conn.execute(
        "INSERT OR IGNORE INTO cli_usage_events
         (id, cli, model, source, source_key, message_id, observed_at, input_tokens, output_tokens, cost_micro_usd)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            id, u.cli, u.model, u.source, u.source_key, u.message_id, u.observed_at,
            u.input_tokens.max(0), u.output_tokens.max(0), u.cost_micro_usd.max(0)
        ],
    )
    .map_err(|e| map_err("record_usage_event", e))?;
    Ok(())
}

pub fn usage_breakdown(conn: &Connection) -> Result<(Vec<UsageBucket>, Vec<UsageBucket>), AppError> {
    let query = |sql: &str| -> Result<Vec<UsageBucket>, AppError> {
        let mut stmt = conn.prepare(sql).map_err(|e| map_err("prepare usage_breakdown", e))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(UsageBucket {
                    cli: r.get(0)?, model: r.get(1)?, runs: r.get(2)?,
                    input_tokens: r.get(3)?, output_tokens: r.get(4)?, cost_micro_usd: r.get(5)?,
                })
            })
            .map_err(|e| map_err("query usage_breakdown", e))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| map_err("collect usage_breakdown", e))
    };
    let by_cli = query(
        "SELECT cli, '', COUNT(*), COALESCE(SUM(input_tokens),0), COALESCE(SUM(output_tokens),0), COALESCE(SUM(cost_micro_usd),0)
         FROM cli_usage_events GROUP BY cli ORDER BY COUNT(*) DESC",
    )?;
    let by_model = query(
        "SELECT cli, COALESCE(model,''), COUNT(*), COALESCE(SUM(input_tokens),0), COALESCE(SUM(output_tokens),0), COALESCE(SUM(cost_micro_usd),0)
         FROM cli_usage_events GROUP BY cli, COALESCE(model,'') ORDER BY SUM(input_tokens)+SUM(output_tokens) DESC",
    )?;
    Ok((by_cli, by_model))
}

pub fn sum_usage_since(conn: &Connection, cli: &str, since_ts: i64) -> Result<(i64, i64, i64), AppError> {
    conn.query_row(
        "SELECT COALESCE(SUM(input_tokens),0), COALESCE(SUM(output_tokens),0), COALESCE(SUM(cost_micro_usd),0)
         FROM cli_usage_events WHERE cli = ?1 AND observed_at >= ?2",
        params![cli, since_ts],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .map_err(|e| map_err("sum_usage_since", e))
}
