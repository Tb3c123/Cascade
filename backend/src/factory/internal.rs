//! `/internal/factory/*` cho MCP tool, xác thực bằng token nội bộ.
pub use gate::gate;
pub use milestone::milestone;
pub use step::step;
use super::plan::{self, MilestoneInput};
use super::{crew, emit, plan_lock, repo, write, FactorySnapshot};
use crate::api::integrations::internal_auth::check;
use crate::auth::unix_now;
use crate::db::thread_repo;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::Value;

mod gate;
mod milestone;
mod step;

#[derive(Deserialize)]
pub struct ProposeReq {
    thread_id: String,
    title: String,
    #[serde(default)]
    reason: String,
    max_rounds: Option<i64>,
    #[serde(default)]
    goal: String,
    plan_path: Option<String>,
    #[serde(default)]
    milestones: Vec<MilestoneInput>,
    /// Các bước kế hoạch ban đầu (tùy chọn).
    #[serde(default)]
    steps: Vec<step::StepInput>,
}

/// Ảnh chụp kèm đội hình vai, chỉ trả cho MCP.
#[derive(Serialize)]
pub struct WithCrew {
    #[serde(flatten)]
    snap: FactorySnapshot,
    crew_roles: Value,
}

pub async fn propose(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<ProposeReq>)
    -> Result<Json<WithCrew>, AppError> {
    check(&st, &headers)?;
    let plan = plan::build(&req.goal, req.plan_path, req.milestones)?;
    let cfg = st.config.clone();
    let out = st.db.run(move |conn| {
        thread_repo::get_thread(conn, &req.thread_id)?
            .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        let now = unix_now();
        // Một giao dịch: bước sai thì không để lại phiên dở.
        let tx = conn.unchecked_transaction().map_err(super::db_err)?;
        let id = write::create(&tx, &req.thread_id, &req.title, &req.reason, req.max_rounds, now)?;
        plan_lock::save(&tx, &id, &plan)?;
        for input in req.steps {
            step::add_plan(&tx, &id, input, now)?;
        }
        let snap = repo::get(&tx, &id)?;
        let crew_roles = crew::roles_of(&tx, &cfg, &id, &req.thread_id)?;
        tx.commit().map_err(super::db_err)?;
        Ok(WithCrew { snap, crew_roles })
    }).await?;
    emit::publish(&st, &out.snap);
    Ok(Json(out))
}

#[derive(Deserialize)]
pub struct StatusReq {
    thread_id: String,
}

pub async fn status(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<StatusReq>)
    -> Result<Json<Option<WithCrew>>, AppError> {
    check(&st, &headers)?;
    let cfg = st.config.clone();
    st.db.run(move |conn| {
        let Some(snap) = repo::get_latest(conn, &req.thread_id)? else { return Ok(None) };
        let crew_roles = crew::roles_of(conn, &cfg, &snap.session_id, &req.thread_id)?;
        Ok(Some(WithCrew { snap, crew_roles }))
    }).await.map(Json)
}
