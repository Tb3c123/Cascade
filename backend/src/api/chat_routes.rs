//! Chat turn dispatch, SSE streaming, Stop signal, and ephemeral Rollover routes.
use crate::auth::{middleware::AuthSession, random_hex, unix_now};
use crate::db::{run_repo, settings_repo, thread_repo};
use crate::error::AppError;
use crate::orchestrator::failover::{spawn_turn, TurnJob};
use crate::orchestrator::rollover_guard::rollover_once;
use crate::orchestrator::router::{plan_route, RouteRequest};
use crate::orchestrator::settings::load_settings;
use crate::runner::stream::StopStatus;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::Json;
use futures_util::stream::Stream;
use serde::Deserialize;
use serde_json::json;
use std::{convert::Infallible, time::Duration};
use tokio::sync::broadcast::error::RecvError;
#[derive(Deserialize)]
pub struct SendMessageReq {
    pub content: String,
    pub cli: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub tier: Option<String>,
    pub auto_failover: Option<bool>,
    pub attachment_ids: Option<Vec<String>>,
}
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
    State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>,
    Json(req): Json<SendMessageReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    let content = req.content.trim().to_string();
    if content.is_empty() {
        return Err(AppError::BadRequest("Nội dung tin nhắn không được trống.".into()));
    }
    let tid = id.clone();
    let (thread, settings) = st.db.run(move |conn| {
        let t = thread_repo::get_thread(conn, &tid)?
            .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        let s = load_settings(conn)?;
        Ok((t, s))
    }).await?;
    if thread.execution_mode == "request" {
        return Err(AppError::NotImplemented("Chế độ request 2 chiều chưa mở ở MVP.".into()));
    }
    let quotas = st.quota.get_all(&st.db, &st.config, false).await.unwrap_or_default();
    let req_cli = req.cli.as_deref().unwrap_or(&thread.preferred_cli);
    let req_tier = req.tier.as_deref().unwrap_or(&thread.preferred_tier);
    if !matches!(req_cli, "auto" | "agy" | "claude" | "codex") {
        return Err(AppError::BadRequest(format!("CLI không hợp lệ: {req_cli}")));
    }
    let req_model = req.model.as_deref().filter(|s| !s.trim().is_empty()).or((!thread.preferred_model.trim().is_empty()).then_some(thread.preferred_model.as_str()));
    let req_effort = req.effort.as_deref().filter(|s| !s.trim().is_empty()).or((!thread.preferred_effort.trim().is_empty()).then_some(thread.preferred_effort.as_str()));
    let candidates = crate::cli_auth::keep_logged_in(&st.config, req_cli, plan_route(&settings, &quotas, &RouteRequest {
        cli: req_cli, model: req_model, effort: req_effort,
        tier: req_tier, agent_role: &thread.agent_role,
        auto_failover: req.auto_failover.unwrap_or(true), now: unix_now(), task_group: None,
    })).await?;
    let first = candidates.first().cloned().ok_or_else(|| AppError::TooManyRequests {
        retry_after: 60, message: "Tất cả CLI đều đang trong thời gian chờ cooldown.".into(),
    })?;
    let run_id = format!("run_{}", random_hex::<8>()?);
    let (tid2, rid2, c_save, cli_first) = (id.clone(), run_id.clone(), content.clone(), first.cli.clone());
    let att_ids = req.attachment_ids.unwrap_or_default();
    let _ticket = st.rollovers.acquire(&id)?; // không gửi chen vào lúc đang nén hoặc tạo chat mới
    let (msg_id, asst_seq, atts) = st.db.run(move |conn| {
        let (user_seq, msg_id, asst_seq) = run_repo::begin_turn(conn, &tid2, &rid2, &c_save, &cli_first, unix_now())?;
        let atts = if att_ids.is_empty() { Vec::new() } else {
            settings_repo::link_attachments(conn, &tid2, user_seq, &att_ids)?
        };
        Ok((msg_id, asst_seq, atts))
    }).await?;
    let user_prompt = content + &settings_repo::format_attachment_prompt(&st.config.attachments_dir(), &atts);
    let ch = st.runs.create(&run_id, &id);
    spawn_turn(st, TurnJob {
        thread, run_id: run_id.clone(), msg_id: msg_id.clone(), asst_seq,
        user_prompt, candidates, guard_cfg: settings.context_guard, ch,
    });
    Ok((StatusCode::ACCEPTED, Json(json!({
        "run_id": run_id, "message_id": msg_id, "cli": first.cli, "model": first.model, "effort": first.effort
    }))))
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
