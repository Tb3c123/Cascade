//! `/internal/factory/*` cho MCP tool, xác thực bằng token nội bộ.
pub use step::step;
use super::write::{self, SessionState};
use super::{emit, repo, FactorySnapshot};
use crate::api::integrations::crew_internal::check;
use crate::auth::unix_now;
use crate::db::thread_repo;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;

mod step;

#[derive(Deserialize)]
pub struct ProposeReq {
    thread_id: String,
    title: String,
    #[serde(default)]
    reason: String,
    max_rounds: Option<i64>,
    /// Các bước kế hoạch ban đầu (tùy chọn).
    #[serde(default)]
    steps: Vec<step::StepInput>,
}

#[derive(Deserialize)]
pub struct GateReq {
    thread_id: String,
    session_id: Option<String>,
    gate: Option<String>,
    status: Option<String>,
}

pub async fn propose(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<ProposeReq>)
    -> Result<Json<FactorySnapshot>, AppError> {
    check(&st, &headers)?;
    let snap = st.db.run(move |conn| {
        thread_repo::get_thread(conn, &req.thread_id)?
            .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        let now = unix_now();
        // Một giao dịch: bước sai thì không để lại phiên dở.
        let tx = conn.unchecked_transaction().map_err(super::db_err)?;
        let id = write::create(&tx, &req.thread_id, &req.title, &req.reason, req.max_rounds, now)?;
        for input in req.steps {
            step::add_plan(&tx, &id, input, now)?;
        }
        let snap = repo::get(&tx, &id)?;
        tx.commit().map_err(super::db_err)?;
        Ok(snap)
    }).await?;
    emit::publish(&st, &snap);
    Ok(Json(snap))
}

pub async fn gate(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<GateReq>)
    -> Result<Json<FactorySnapshot>, AppError> {
    check(&st, &headers)?;
    let snap = st.db.run(move |conn| {
        let cur = repo::owned(conn, &req.thread_id, req.session_id.as_deref())?;
        let (status, gate) = match (req.status.as_deref(), req.gate.as_deref()) {
            (Some(s @ ("done" | "cancelled")), _) => (s, None),
            (None, g @ (None | Some("pre_commit" | "round_limit"))) => ("active", g),
            _ => return Err(AppError::BadRequest("gate hoặc status không hợp lệ.".into())),
        };
        let open = matches!(cur.status.as_str(), "active" | "waiting_po");
        // Agent được bỏ đề xuất của mình, nhưng không tự duyệt hay tự qua cổng hết vòng.
        let stuck = cur.gate.as_deref() == Some("round_limit") && status != "cancelled" && gate != Some("round_limit");
        if !(open || (cur.status == "proposed" && status == "cancelled")) || stuck {
            return Err(AppError::Conflict("Phiên Factory đang chờ PO hoặc đã đóng.".into()));
        }
        let next = SessionState { status, gate, stop_reason: cur.stop_reason.as_deref(), max_rounds: cur.max_rounds };
        write::save(conn, &cur.session_id, next, unix_now())?;
        repo::get(conn, &cur.session_id)
    }).await?;
    emit::publish(&st, &snap);
    Ok(Json(snap))
}
