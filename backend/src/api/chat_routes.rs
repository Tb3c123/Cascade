//! Chat turn dispatch, SSE streaming, Stop signal, and the retired Rollover route.
use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::orchestrator::turn_start::TurnReq;
use crate::runner::stream::StopStatus;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::Json;
use futures_util::stream::{Stream, StreamExt};
use serde::Deserialize;
use std::{convert::Infallible, time::Duration};
use tokio::sync::broadcast::error::RecvError;
#[derive(Deserialize)]
pub struct StreamQuery { pub run_id: String }
#[derive(Deserialize)]
pub struct StopReq { pub run_id: String }
pub async fn send_message(
    State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>, Json(req): Json<TurnReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    Ok((StatusCode::ACCEPTED, Json(crate::worktree::prepare::send(st, id, req).await?)))
}
pub async fn stream_events(
    State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>,
    Query(q): Query<StreamQuery>,
    headers: HeaderMap,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, AppError> {
    let last_id = headers.get("last-event-id").and_then(|v| v.to_str().ok()).and_then(|s| s.parse::<u64>().ok());
    let (replay, mut rx, done) = st.runs.subscribe(&id, &q.run_id, last_id)?;
    // Đọc sau khi đã nối luồng nên không sót sự kiện nào. Không có `id`, để `Last-Event-ID` vẫn trỏ sự kiện thật.
    let mut first = st.runs.get(&q.run_id).map(|c| c.snapshot(&q.run_id));
    if let Some(data) = first.as_mut() { crate::factory::emit::attach(&st, &id, data).await; }
    let first = first.map(|d| Event::default().event("run_snapshot").data(d.to_string()));
    let events = futures_util::stream::iter(first.map(Ok)).chain(async_stream(replay, &mut rx, done));
    Ok(Sse::new(events).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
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
/// Bỏ từ 0.44.1. Giữ đường dẫn để tab còn mở bản cũ nhận được lời giải thích.
pub async fn rollover_thread(AuthSession(_): AuthSession) -> AppError {
    AppError::Gone("Tính năng Wrap-up tạo chat mới đã được thay bằng tự động làm mới ngữ cảnh trong cùng chat.".into())
}
