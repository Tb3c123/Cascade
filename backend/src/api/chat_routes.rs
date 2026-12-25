//! Chat turn dispatch, SSE streaming, Stop signal, and ephemeral Rollover routes.
use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::orchestrator::rollover_guard::rollover_once;
use crate::orchestrator::turn_start::{start_turn, StartedTurn, TurnReq};
use crate::runner::stream::StopStatus;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::Json;
use futures_util::stream::Stream;
use serde::Deserialize;
use std::{convert::Infallible, time::Duration};
use tokio::sync::broadcast::error::RecvError;
#[derive(Deserialize)]
pub struct StreamQuery { pub run_id: String }
#[derive(Deserialize)]
pub struct StopReq { pub run_id: String }
#[derive(Deserialize)]
pub struct RolloverReq {
    pub cli: Option<String>,
    #[serde(default)]
    pub create_new_thread: Option<bool>,
    #[serde(default)]
    pub prepare: bool,
    #[serde(default)]
    pub zero_cost: bool,
}
pub async fn send_message(
    State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>, Json(req): Json<TurnReq>,
) -> Result<(StatusCode, Json<StartedTurn>), AppError> {
    Ok((StatusCode::ACCEPTED, Json(start_turn(st, id, req).await?)))
}
pub async fn stream_events(
    State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>,
    Query(q): Query<StreamQuery>,
    headers: HeaderMap,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, AppError> {
    let last_id = headers.get("last-event-id").and_then(|v| v.to_str().ok()).and_then(|s| s.parse::<u64>().ok());
    let (replay, mut rx, done) = st.runs.subscribe(&id, &q.run_id, last_id)?;
    Ok(Sse::new(async_stream(replay, &mut rx, done)).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}
fn async_stream(
    replay: Vec<crate::runner::stream::SseEnvelope>,
    rx: &mut tokio::sync::broadcast::Receiver<crate::runner::stream::SseEnvelope>,
    already_done: bool,
) -> impl Stream<Item = Result<Event, Infallible>> {
    let rx_owned = rx.resubscribe();
    futures_util::stream::unfold((replay, 0usize, already_done, false, rx_owned), |(rep, idx, done, closed, mut r)| async move {
        if closed { return None; }
        if idx < rep.len() {
            let env = &rep[idx];
            let end = matches!(env.event.as_str(), "done" | "error");
            let ev = Event::default().id(env.id.to_string()).event(&env.event).data(env.data.to_string());
            return Some((Ok(ev), (rep, idx + 1, done, end, r)));
        }
        if done { return None; }
        loop {
            match r.recv().await {
                Ok(env) => {
                    let end = matches!(env.event.as_str(), "done" | "error");
                    let ev = Event::default().id(env.id.to_string()).event(&env.event).data(env.data.to_string());
                    return Some((Ok(ev), (rep, idx, false, end, r)));
                }
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => return None,
            }
        }
    })
}
pub async fn stop_run(
    State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>, Json(req): Json<StopReq>,
) -> Result<StatusCode, AppError> {
    match st.runs.stop(&id, &req.run_id) {
        StopStatus::Stopping => Ok(StatusCode::ACCEPTED),
        StopStatus::AlreadyDone => Ok(StatusCode::NO_CONTENT),
        StopStatus::NotFound => Err(AppError::NotFound("Không tìm thấy lượt chạy.".into())),
    }
}
pub async fn rollover_thread(
    State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>, Json(req): Json<RolloverReq>,
) -> Result<Json<serde_json::Value>, AppError> {
    let create = req.create_new_thread.unwrap_or(true);
    Ok(Json(rollover_once(&st, id, req.cli.as_deref(), create, req.prepare, req.zero_cost).await?))
}
