//! `/internal/factory/gate`: agent xin cổng, hủy, hoặc chốt sau khi PO cho Deliver.
use super::super::plan::DONE;
use super::super::write::{self, SessionState};
use super::super::{closed, emit, repo, FactorySnapshot};
use crate::api::integrations::internal_auth::check;
use crate::auth::unix_now;
use crate::error::AppError;
use crate::state::AppState;
use axum::{extract::State, http::HeaderMap, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct GateReq {
    thread_id: String,
    session_id: Option<String>,
    gate: Option<String>,
    status: Option<String>,
}

fn conflict<T>(msg: impl Into<String>) -> Result<T, AppError> { Err(AppError::Conflict(msg.into())) }

/// Trước commit: đủ mốc và có worker QC độc lập đạt 0 lỗi ở vòng hiện tại.
fn ready_to_commit(snap: &FactorySnapshot) -> Result<(), AppError> {
    let left = snap.plan.iter().flat_map(|p| &p.milestones).find(|m| m.stage != "deliver" && m.status != DONE);
    if let Some(m) = left {
        return conflict(format!("Mốc {} chưa xong, chưa được mở cổng pre_commit.", m.id));
    }
    // PO đã chấp nhận kèm lỗi thì không đòi QC sạch nữa.
    let accepted = snap.stop_reason.as_deref() == Some("accepted_with_defects");
    let verified = snap.steps.iter().any(|s| s.stage == "qc" && s.round_no == snap.round && s.worker_id.is_some()
        && s.permission == "verify" && s.status == "done" && s.defects == 0);
    if !accepted && !verified {
        return conflict("Chưa có worker QC độc lập (quyền verify) đạt 0 lỗi ở vòng hiện tại.");
    }
    Ok(())
}

pub async fn gate(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<GateReq>)
    -> Result<Json<FactorySnapshot>, AppError> {
    check(&st, &headers)?;
    let (snap, task) = st.db.run(move |conn| {
        let cur = repo::owned(conn, &req.thread_id, req.session_id.as_deref())?;
        let (status, gate) = match (req.status.as_deref(), req.gate.as_deref()) {
            (Some("done"), _) if cur.deliver_approved_at.is_some() => ("done", None),
            (Some("done"), _) => return conflict("Chỉ PO được chốt dây chuyền; agent chờ PO bấm Chốt & Deliver."),
            (Some(s @ "cancelled"), _) => (s, None),
            (None, g @ (None | Some("pre_commit" | "round_limit"))) => ("active", g),
            _ => return Err(AppError::BadRequest("gate hoặc status không hợp lệ.".into())),
        };
        let open = matches!(cur.status.as_str(), "active" | "waiting_po");
        // Agent được bỏ đề xuất của mình, nhưng không tự duyệt hay tự qua cổng hết vòng.
        let stuck = cur.gate.as_deref() == Some("round_limit") && status != "cancelled" && gate != Some("round_limit");
        // Cổng pre_commit chỉ PO mở được; agent chỉ được giữ nguyên hoặc hủy dây chuyền.
        let locked = cur.gate.as_deref() == Some("pre_commit") && status != "cancelled" && gate != Some("pre_commit");
        if !(open || (cur.status == "proposed" && status == "cancelled")) || stuck || locked {
            return conflict("Phiên Factory đang chờ PO hoặc đã đóng.");
        }
        if gate == Some("pre_commit") { ready_to_commit(&cur)?; }
        let next = SessionState { status, gate, stop_reason: cur.stop_reason.as_deref(), max_rounds: cur.max_rounds };
        write::save(conn, &cur.session_id, next, unix_now())?;
        let snap = repo::get(conn, &cur.session_id)?;
        let task = closed::task_of(conn, &snap)?;
        Ok((snap, task))
    }).await?;
    emit::publish(&st, &snap);
    closed::notify(&st, &snap, task);
    Ok(Json(snap))
}
