use crate::auth::unix_now;
use crate::db::usage_repo;
use crate::error::AppError;
use crate::orchestrator::settings::load_settings;
use crate::state::AppState;
use axum::{extract::State, http::HeaderMap, Json};
use serde_json::{json, Value};

pub async fn cli_budget(State(st): State<AppState>, headers: HeaderMap) -> Result<Json<Value>, AppError> {
    let token = headers.get("x-internal-token").and_then(|v| v.to_str().ok()).unwrap_or("");
    if token != st.internal_token { return Err(AppError::Unauthorized("Invalid internal token".into())); }
    let quotas = st.quota.get_all(&st.db, &st.config, false).await?;
    let (settings, usage) = st.db.run(move |conn| {
        let settings = load_settings(conn)?;
        let now = unix_now();
        let mut rows = Vec::new();
        for cli in ["agy", "claude", "codex"] {
            let since = now - 86_400;
            let runs: i64 = conn.query_row(
                "SELECT COUNT(*) FROM cli_usage_events WHERE cli = ?1 AND observed_at >= ?2",
                rusqlite::params![cli, since], |r| r.get(0),
            ).map_err(|e| AppError::Internal(format!("count runs: {e}")))?;
            rows.push((cli.to_string(), runs, usage_repo::sum_usage_since(conn, cli, since)?));
        }
        Ok((settings, rows))
    }).await?;
    let clis: Vec<Value> = usage.into_iter().map(|(cli, runs, (input, output, cost))| {
        let q = quotas.iter().find(|q| q.cli == cli);
        let h5 = q.and_then(|q| q.h5_used_pct);
        let week = q.and_then(|q| q.week_used_pct);
        let free = q.and_then(|q| q.plan_type.as_deref()) == Some("free");
        let warn = free || h5.is_some_and(|p| p >= settings.quota_rotate_pct as f64)
            || week.is_some_and(|p| p >= settings.quota_rotate_pct as f64);
        json!({"cli": cli, "plan_type": q.and_then(|q| q.plan_type.clone()), "h5_used_pct": h5,
            "week_used_pct": week, "cooldown_until": q.and_then(|q| q.cooldown_until), "runs_24h": runs,
            "tokens_24h": input + output, "cost_24h_usd": cost as f64 / 1_000_000.0,
            "note": if warn {"Gói free hoặc quota gần ngưỡng xoay; cân nhắc CLI khác."} else {""}})
    }).collect();
    Ok(Json(json!({"quota_rotate_pct": settings.quota_rotate_pct, "task_routes": settings.task_routes, "clis": clis})))
}
