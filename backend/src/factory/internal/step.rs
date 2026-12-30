//! Ghi hoặc cập nhật một bước `crew_steps`.
use super::super::{db_err, emit, plan_lock, repo, state, FactorySnapshot, FactoryStep};
use crate::api::integrations::internal_auth::check;
use crate::auth::{random_hex, unix_now};
use crate::error::AppError;
use crate::state::AppState;
use axum::{extract::State, http::HeaderMap, Json};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::Value;

const MAX_SUMMARY_CHARS: usize = 2000;
const MAX_EVIDENCE_BYTES: usize = 64 * 1024;

/// `step_id` bỏ trống = bước mới (bắt buộc `stage`, `role`); trường bỏ trống giữ giá trị cũ.
/// `worker_id` và quyền chỉ cầu nối `delegate_to_cli` ghi được, agent không tự khai worker QC.
#[derive(Deserialize, Default)]
pub struct StepInput {
    step_id: Option<String>,
    round_no: Option<i64>,
    stage: Option<String>,
    role: Option<String>,
    cli: Option<String>,
    status: Option<String>,
    defects: Option<i64>,
    summary: Option<String>,
    evidence: Option<Value>,
}

#[derive(Deserialize)]
pub struct StepReq {
    thread_id: String,
    session_id: Option<String>,
    #[serde(flatten)]
    input: StepInput,
}

fn bad<T>(msg: &str) -> Result<T, AppError> { Err(AppError::BadRequest(msg.into())) }

/// Gộp dữ liệu mới lên bước cũ và kiểm giá trị.
fn merge(snap: &FactorySnapshot, old: Option<&FactoryStep>, i: &StepInput, now: i64) -> Result<FactoryStep, AppError> {
    let mut s = match old {
        Some(o) => o.clone(),
        None => FactoryStep {
            id: format!("step_{}", random_hex::<8>()?), seq: snap.steps.last().map_or(1, |s| s.seq + 1),
            round_no: snap.round, stage: String::new(), role: String::new(), cli: String::new(),
            permission: "write".into(), worker_id: None, message_id: None, status: "pending".into(),
            defects: 0, summary: String::new(), has_evidence: false, started_at: now, ended_at: None,
        },
    };
    if old.is_some_and(|o| i.stage.as_ref().is_some_and(|v| *v != o.stage) || i.round_no.is_some_and(|v| v != o.round_no)) {
        return bad("Không được đổi stage hoặc vòng của bước đã ghi.");
    }
    let text = |new: &Option<String>, cur: &str| new.clone().unwrap_or_else(|| cur.to_string());
    (s.stage, s.role, s.cli) = (text(&i.stage, &s.stage), text(&i.role, &s.role), text(&i.cli, &s.cli));
    s.status = text(&i.status, &s.status);
    s.round_no = i.round_no.unwrap_or_else(|| if old.is_some() { s.round_no } else { state::next_round(snap, &s.stage) });
    s.defects = i.defects.unwrap_or(s.defects);
    s.summary = text(&i.summary, &s.summary).chars().take(MAX_SUMMARY_CHARS).collect();
    if !state::STAGES.contains(&s.stage.as_str()) { return bad("stage phải là plan, dev, qc hoặc deliver."); }
    if !state::STATUSES.contains(&s.status.as_str()) { return bad("Trạng thái bước không hợp lệ."); }
    if !state::PERMISSIONS.contains(&s.permission.as_str()) { return bad("Quyền phải là read_only, verify hoặc write."); }
    if s.role.trim().is_empty() { return bad("Bước cần vai trò."); }
    if s.round_no < 1 || s.defects < 0 { return bad("Số vòng hoặc số lỗi không hợp lệ."); }
    // Đồng hồ bắt đầu tính từ lúc thật sự chạy.
    if s.status == "running" && old.is_some_and(|o| o.status == "pending") { s.started_at = now; }
    if state::is_terminal(&s.status) { s.ended_at = s.ended_at.or(Some(now)); }
    Ok(s)
}

fn write_step(conn: &Connection, session_id: &str, s: &FactoryStep, evidence: Option<&Value>, now: i64) -> Result<(), AppError> {
    let evidence = evidence.filter(|v| !v.is_null()).map(Value::to_string);
    if evidence.as_ref().is_some_and(|e| e.len() > MAX_EVIDENCE_BYTES) { return bad("Bằng chứng quá 64 KB."); }
    conn.execute(
        "INSERT INTO crew_steps (id, session_id, seq, round_no, stage, role, cli, permission, worker_id, message_id,
           status, defects, summary, evidence_json, started_at, ended_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
         ON CONFLICT(id) DO UPDATE SET role = ?6, cli = ?7, permission = ?8, worker_id = ?9, message_id = ?10,
           status = ?11, defects = ?12, summary = ?13, evidence_json = COALESCE(?14, evidence_json),
           started_at = ?15, ended_at = ?16",
        params![s.id, session_id, s.seq, s.round_no, s.stage, s.role, s.cli, s.permission, s.worker_id, s.message_id,
            s.status, s.defects, s.summary, evidence, s.started_at, s.ended_at],
    ).map_err(db_err)?;
    conn.execute("UPDATE crew_sessions SET rev = rev + 1, updated_at = ?2 WHERE id = ?1", params![session_id, now])
        .map_err(db_err)?;
    Ok(())
}

fn apply(conn: &Connection, session: &FactorySnapshot, input: &StepInput, now: i64) -> Result<(), AppError> {
    let old = match &input.step_id {
        Some(id) => Some(session.steps.iter().find(|s| &s.id == id)
            .ok_or_else(|| AppError::NotFound("Không tìm thấy bước Factory.".into()))?),
        None => None,
    };
    let next = merge(session, old, input, now)?;
    state::guard(session, old, &next.stage, next.round_no, &next.status)?;
    if next.status == "running" && !old.is_some_and(|o| o.status == "running") {
        plan_lock::check_stage(session, &next.stage)?;
    }
    // Worker QC chưa trả kết quả (`ended_at` trống) thì chưa được chấm đạt.
    if next.stage == "qc" && next.status == "done" && old.is_some_and(|o| o.worker_id.is_some() && o.ended_at.is_none()) {
        return Err(AppError::Conflict("Worker QC còn đang chạy, chờ xong rồi mới báo kết quả.".into()));
    }
    write_step(conn, &session.session_id, &next, input.evidence.as_ref(), now)?;
    // Chỉ xét cổng đúng lúc QC vừa kết thúc, gọi lại để bổ sung bằng chứng không dựng cổng lần nữa.
    let finished = |status: &str| matches!(status, "done" | "failed");
    if next.stage == "qc" && finished(&next.status) && !old.is_some_and(|o| finished(&o.status)) {
        state::after_qc(conn, &repo::get(conn, &session.session_id)?, &next, now)?;
    }
    Ok(())
}

/// Bước đi kèm đề xuất: chỉ là kế hoạch, chưa chạy.
pub(super) fn add_plan(conn: &Connection, session_id: &str, input: StepInput, now: i64) -> Result<(), AppError> {
    if input.step_id.is_some() { return bad("Đề xuất không nhận step_id."); }
    apply(conn, &repo::get(conn, session_id)?, &input, now)
}

pub async fn step(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<StepReq>)
    -> Result<Json<FactorySnapshot>, AppError> {
    check(&st, &headers)?;
    let snap = st.db.run(move |conn| {
        let session = repo::owned(conn, &req.thread_id, req.session_id.as_deref())?;
        apply(conn, &session, &req.input, unix_now())?;
        repo::get(conn, &session.session_id)
    }).await?;
    emit::publish(&st, &snap);
    Ok(Json(snap))
}
