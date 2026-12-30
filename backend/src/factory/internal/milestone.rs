//! `/internal/factory/milestone`: đánh dấu mốc theo đúng thứ tự đã khóa.
use super::super::{db_err, emit, plan_lock, repo, FactorySnapshot};
use crate::api::integrations::internal_auth::check;
use crate::auth::unix_now;
use crate::error::AppError;
use crate::state::AppState;
use axum::{extract::State, http::HeaderMap, Json};
use rusqlite::params;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct MilestoneReq {
    thread_id: String,
    session_id: Option<String>,
    milestone_id: String,
    status: String,
    #[serde(default)]
    summary: String,
}

pub async fn milestone(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<MilestoneReq>)
    -> Result<Json<FactorySnapshot>, AppError> {
    check(&st, &headers)?;
    let snap = st.db.run(move |conn| {
        let cur = repo::owned(conn, &req.thread_id, req.session_id.as_deref())?;
        let now = unix_now();
        let plan = plan_lock::advance(&cur, &req.milestone_id, &req.status, &req.summary, now)?;
        plan_lock::save(conn, &cur.session_id, &plan)?;
        conn.execute("UPDATE crew_sessions SET rev = rev + 1, updated_at = ?2 WHERE id = ?1", params![cur.session_id, now])
            .map_err(db_err)?;
        repo::get(conn, &cur.session_id)
    }).await?;
    emit::publish(&st, &snap);
    Ok(Json(snap))
}
