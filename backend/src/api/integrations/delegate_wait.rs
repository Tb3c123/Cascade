//! `POST /internal/delegate/wait` và `/cancel` cho job giao việc song song.
use super::delegate::authorize;
use super::delegate_jobs::{Job, LOST_JOB};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::time::{timeout_at, Instant};

/// Dưới hard timeout 3 phút của MCP client.
const MAX_WAIT_SECS: u64 = 140;
const CANCEL_WAIT: Duration = Duration::from_secs(8);

#[derive(Deserialize)]
pub struct WaitReq {
    pub job_ids: Vec<String>,
    #[serde(default)]
    pub thread_id: String,
    pub wait_secs: Option<u64>,
}

#[derive(Deserialize)]
pub struct CancelReq {
    pub job_id: String,
    #[serde(default)]
    pub thread_id: String,
}

/// Chờ tới `deadline`; job chưa xong thì báo `running` (gồm cả đang xếp hàng).
async fn settle(job: &Job, deadline: Instant) -> Value {
    let mut rx = job.done.subscribe();
    let done = timeout_at(deadline, async { rx.wait_for(Option::is_some).await.ok().and_then(|v| v.clone()) }).await;
    let mut out = done.ok().flatten().unwrap_or_else(|| json!({"status": "running", "worker_id": job.worker_id}));
    out["job_id"] = json!(job.id);
    out
}

pub async fn wait(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<WaitReq>) -> Result<Json<Value>, AppError> {
    authorize(&st, &headers)?;
    let deadline = Instant::now() + Duration::from_secs(req.wait_secs.unwrap_or(MAX_WAIT_SECS).min(MAX_WAIT_SECS));
    let mut jobs = Vec::new();
    for id in &req.job_ids {
        jobs.push(match st.delegates.get(id, &req.thread_id) {
            Some(job) => settle(&job, deadline).await,
            None => json!({"job_id": id, "status": "lost", "ok": false, "text": LOST_JOB}),
        });
    }
    Ok(Json(json!({ "jobs": jobs })))
}

pub async fn cancel(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<CancelReq>) -> Result<Json<Value>, AppError> {
    authorize(&st, &headers)?;
    let job = st.delegates.get(&req.job_id, &req.thread_id).ok_or_else(|| AppError::NotFound(LOST_JOB.into()))?;
    job.channel.cancel();
    Ok(Json(settle(&job, Instant::now() + CANCEL_WAIT).await))
}
