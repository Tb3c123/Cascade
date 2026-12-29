//! Chính sách AI và Kill Switch của máy này: chỉ phiên đăng nhập cục bộ, không mở CORS.
use super::input::Input;
use crate::auth::middleware::AuthSession;
use crate::auth::unix_now;
use crate::error::AppError;
use crate::rooms::auto::{ledger, policy, Policy};
use crate::state::AppState;
use axum::extract::State;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct PolicyReq {
    presence: Option<String>,
    away_plan: Option<bool>,
    paused: Option<bool>,
    daily_budget: Option<i64>,
    soft_limit: Option<i64>,
    hard_cap: Option<i64>,
}

async fn view(st: &AppState) -> Result<Json<Value>, AppError> {
    let out = st
        .db
        .run(|c| {
            let p = policy::load(c)?;
            let usage = json!({
                "used_24h": ledger::count_24h(c, unix_now())?, "daily_budget": p.daily_budget,
                "soft_limit": p.soft_limit, "hard_cap": p.hard_cap, "fail_streak": p.fail_streak,
                "running": ledger::has_running(c)?,
            });
            Ok(json!({ "policy": p, "usage": usage }))
        })
        .await?;
    Ok(Json(out))
}

pub async fn get(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    view(&st).await
}

pub async fn put(State(st): State<AppState>, AuthSession(_): AuthSession, Input(req): Input<PolicyReq>) -> Result<Json<Value>, AppError> {
    if req.presence.as_deref().is_some_and(|p| !["online", "away", "busy"].contains(&p)) {
        return Err(AppError::BadRequest("Trạng thái chỉ nhận online, away hoặc busy.".into()));
    }
    let announce = req.presence.is_some() || req.away_plan.is_some() || req.paused.is_some();
    let saved: Policy = st
        .db
        .run(move |c| {
            let mut p = policy::load(c)?;
            p.presence = req.presence.unwrap_or(p.presence);
            p.away_plan = req.away_plan.unwrap_or(p.away_plan);
            p.paused = req.paused.unwrap_or(p.paused);
            p.daily_budget = req.daily_budget.unwrap_or(p.daily_budget).clamp(1, 100);
            p.soft_limit = req.soft_limit.unwrap_or(p.soft_limit).clamp(1, 20);
            p.hard_cap = req.hard_cap.unwrap_or(p.hard_cap).clamp(p.soft_limit, 50);
            policy::save(c, p, unix_now())
        })
        .await?;
    if announce {
        super::presence::sync_hosts(&st, &saved).await?;
    }
    view(&st).await
}

/// Kill Switch của máy này: tạm dừng bền vững và hủy ngay lượt tự động đang chạy.
pub async fn stop(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    let (saved, running) = st
        .db
        .run(|c| {
            let now = unix_now();
            let mut p = policy::load(c)?;
            p.paused = true;
            Ok((policy::save(c, p, now)?, ledger::stop_running(c, None, now)?))
        })
        .await?;
    for (thread_id, run_id) in running {
        st.runs.stop(&thread_id, &run_id);
    }
    super::presence::sync_hosts(&st, &saved).await?;
    view(&st).await
}
