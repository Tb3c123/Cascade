//! Chủ máy duyệt hoặc bỏ kế hoạch chờ: chỉ phiên đăng nhập cục bộ, không mở CORS.
use super::input::Input;
use crate::auth::middleware::AuthSession;
use crate::db::rooms::err;
use crate::db::thread_repo;
use crate::error::AppError;
use crate::rooms::auto::source::{self, Origin, Source};
use crate::rooms::auto::{git_state, store};
use crate::rooms::git_target::{directive, local_origin};
use crate::rooms::peer_runtime::ping_store::PeerPing;
use crate::rooms::peer_runtime::{job, settle_ping};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ContinueReq {
    plan_hash: String,
    execution_mode: Option<String>,
}

fn stale() -> AppError {
    AppError::Conflict("Kế hoạch, tin hoặc Git đã thay đổi; hãy bỏ kế hoạch này rồi chạy lại.".into())
}

async fn held(st: &AppState, msg_id: &str) -> Result<(store::Plan, PeerPing), AppError> {
    let id = msg_id.to_string();
    st.db.run(move |c| {
        let plan = store::held(c)?.into_iter().find(|p| p.msg_id == id)
            .ok_or_else(|| AppError::NotFound("Không còn kế hoạch nào chờ ở ping này.".into()))?;
        Ok((plan, store::ping(c, &id)?))
    }).await
}

pub async fn list(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    let items = st.db.run(store::held).await?;
    Ok(Json(json!({ "items": items })))
}

pub async fn discard(State(st): State<AppState>, AuthSession(_): AuthSession, Path(msg_id): Path<String>) -> Result<StatusCode, AppError> {
    let (_, ping) = held(&st, &msg_id).await?;
    let p = ping.clone();
    st.db.run(move |c| store::set_state(c, &p, "acked", "stopped")).await?;
    source::announce(&st, &ping, "acked", "stopped").await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn resume(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(msg_id): Path<String>,
    Input(req): Input<ContinueReq>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let mode = req.execution_mode.unwrap_or_else(|| "edit".into());
    if !["plan", "edit", "auto"].contains(&mode.as_str()) {
        return Err(AppError::BadRequest("Chế độ chạy tiếp chỉ nhận plan, edit hoặc auto.".into()));
    }
    let (plan, ping) = held(&st, &msg_id).await?;
    if plan.hold != "plan_ready" || plan.plan_hash != req.plan_hash {
        return Err(stale());
    }
    let tid = plan.thread_id.clone();
    let thread = st.db.run(move |c| thread_repo::get_thread(c, &tid)).await?.ok_or_else(stale)?;
    let cwd = thread.workspace_path.clone().unwrap_or_default();
    if git_state(&cwd).await != Some((plan.head.clone(), String::new())) {
        return Err(stale());
    }
    let src = source::load(&st, &ping).await?.ok_or_else(stale)?;
    let (p, tid, m) = (ping.clone(), thread.id.clone(), mode.clone());
    st.db.run(move |c| {
        // Hai lần bấm cùng lúc: chỉ lần giữ chỗ được mới chạy.
        if !store::take(c, &p)? { return Err(AppError::Conflict("Ping này đang được làm hoặc đã trả lời.".into())); }
        c.execute("UPDATE threads SET execution_mode = ?2 WHERE id = ?1", [&tid, &m]).map_err(err)?;
        Ok(())
    }).await?;
    let mut thread = thread;
    thread.execution_mode = mode;
    let run = match start(&st, thread, &ping, &src).await {
        Ok(run) => run,
        Err(e) => {
            let p = ping.clone();
            st.db.run(move |c| store::set_state(c, &p, "acked", "plan_ready")).await?;
            return Err(e);
        }
    };
    source::announce(&st, &ping, "working", "").await;
    let out = json!({ "thread_id": run.thread_id, "run_id": run.run_id, "branch": run.branch });
    match src.origin {
        Origin::Host { me, message } => { tokio::spawn(super::ping_run::settle(st, me, *message, run)); }
        Origin::Member(room) => { tokio::spawn(settle_ping(st, room, ping.msg_id, ping.channel_id, run)); }
    }
    Ok((StatusCode::CREATED, Json(out)))
}

async fn start(st: &AppState, thread: thread_repo::ThreadRow, ping: &PeerPing, src: &Source) -> Result<job::Started, AppError> {
    let origin = local_origin(st, src.workspace_id.as_deref()).await;
    let prompt = format!(
        "Chủ máy đã đọc và duyệt kế hoạch ở trên. Hãy thực hiện đúng kế hoạch đó.{}\n\nLàm xong thì tóm tắt ngắn.",
        directive(&src.git, &ping.room_id, &format!("ping-{}", ping.seq), &origin)
    );
    job::run(st, thread, prompt).await
}
