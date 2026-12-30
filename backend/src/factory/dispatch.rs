//! Điều lệnh 1 bấm: chuyển kế hoạch chờ duyệt từ phòng Trao đổi sang một Thread Factory sạch.
use super::badge::{self, FactoryDispatchCard};
use super::handoff::{self, Located, Move};
use super::{emit, packet, FactorySnapshot};
use crate::auth::{middleware::AuthSession, random_hex, unix_now};
use crate::db::thread_repo::{self, ThreadRow};
use crate::error::AppError;
use crate::state::AppState;
use crate::worktree::{ops, state as wt_state, store::Worktree};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::json;
use std::path::PathBuf;

/// Tuần tự hóa điều lệnh: bấm hai lần không thể tạo hai Thread hay hai worktree.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const BUSY: &str = "Dự án đang có dây chuyền Factory chạy trên cây mã chính. Hãy chờ xong hoặc bật worktree riêng.";

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct DispatchReq {
    session_id: Option<String>,
    worktree: bool,
    brief: Option<String>,
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, AppError> {
    tokio::task::spawn_blocking(f).await.map_err(|e| AppError::Internal(format!("điều lệnh: {e}")))
}

fn busy() -> Response {
    let body = json!({ "code": "factory_tree_busy", "error": BUSY, "message": BUSY });
    (StatusCode::CONFLICT, Json(body)).into_response()
}

async fn reply(st: &AppState, factory: FactorySnapshot, created: bool) -> Result<Response, AppError> {
    let id = factory.thread_id.clone();
    let (thread, wt) = st.db.run(move |c| Ok((thread_repo::get_thread(c, &id)?, wt_state::status(c, &id)?))).await?;
    let mut thread = json!(thread.ok_or_else(|| AppError::NotFound("Không tìm thấy Thread Factory.".into()))?);
    if let Some(w) = wt { thread["worktree_state"] = json!(w.state); }
    Ok(Json(json!({ "thread": thread, "factory": factory, "created": created })).into_response())
}

/// Thread Factory kế thừa thiết lập của phòng nguồn, không nối `parent_thread_id` để giữ ghim.
fn factory_row(source: ThreadRow, title: &str, tree: Option<String>) -> Result<ThreadRow, AppError> {
    let now = unix_now();
    let kind = if source.kind == "schedule" { "personal".into() } else { source.kind.clone() };
    Ok(ThreadRow {
        id: format!("thr_{}", random_hex::<8>()?), title: title.to_string(), workspace_path: tree, kind,
        workflow: super::MODE.into(), parent_thread_id: None, checkpoint_summary: None, worktree_branch: None,
        created_at: now, updated_at: now, archived_at: None, pinned_at: None, ..source
    })
}

async fn make_worktree(st: &AppState, row: &mut ThreadRow) -> Result<Worktree, AppError> {
    let ws = row.workspace_id.clone()
        .ok_or_else(|| AppError::BadRequest("Chat tự do không thuộc dự án nên không làm trên nhánh riêng được.".into()))?;
    let repo = PathBuf::from(row.workspace_path.clone().unwrap_or_default());
    let (root, r, id, title) = (st.config.data_dir.join("worktrees"), repo.clone(), row.id.clone(), row.title.clone());
    let remote = row.is_remote_run;
    let made = blocking(move || ops::create(&r, &root, &ws, &id, &title, None, remote)).await?.map_err(AppError::BadRequest)?;
    let path = made.path.to_string_lossy().into_owned();
    row.workspace_path = Some(path.clone());
    row.worktree_branch = Some(made.branch.clone());
    Ok(Worktree { thread_id: row.id.clone(), repo_path: repo.to_string_lossy().into_owned(), path, branch: made.branch, base_ref: made.base_ref })
}

/// Giao dịch không thành thì gỡ worktree và bản chụp vừa tạo.
async fn undo(wt: Option<Worktree>, plan_copy: Option<String>) {
    let _ = blocking(move || {
        if let Some(w) = wt { let _ = ops::remove(w.repo_path.as_ref(), w.path.as_ref(), &w.branch, true); }
        if let Some(p) = plan_copy { let _ = std::fs::remove_file(p); }
    }).await;
}

pub async fn dispatch(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>,
    Json(req): Json<DispatchReq>) -> Result<Response, AppError> {
    let _one = ONE_AT_A_TIME.lock().await;
    let (tid, sid) = (id.clone(), req.session_id.clone());
    let (source, snap, tree) = match st.db.run(move |c| handoff::locate(c, &tid, sid.as_deref())).await? {
        Located::Done(snap) => return reply(&st, *snap, false).await,
        Located::Ready { source, snap, tree } => (*source, *snap, tree),
    };
    if let Some(t) = tree.clone().filter(|_| !req.worktree) {
        if st.db.run(move |c| handoff::tree_busy(c, &t)).await? { return Ok(busy()) }
    }
    // Chụp từ thư mục của phòng nguồn (nơi agent vừa viết kế hoạch), trước khi đổi sang cây mã đích.
    let plan_path = snap.plan.as_ref().and_then(|p| p.plan_path.clone());
    let from = source.workspace_path.clone().map(PathBuf::from);
    let mut row = factory_row(source, &snap.title, tree)?;
    let wt = if req.worktree { Some(make_worktree(&st, &mut row).await?) } else { None };
    let (data, sid) = (st.config.data_dir.clone(), snap.session_id.clone());
    let copied = blocking(move || match (from, plan_path) {
        (Some(ws), Some(p)) => packet::snapshot_plan(&data, &ws, &p, &sid),
        _ => Ok(None),
    }).await.and_then(|r| r);
    let plan_copy = match copied {
        Ok(p) => p.map(|p| p.to_string_lossy().into_owned()),
        Err(e) => { undo(wt, None).await; return Err(e) }
    };
    let plan = Move { source_id: id.clone(), session_id: snap.session_id, row, worktree: wt.clone(),
        plan_copy: plan_copy.clone(), brief: req.brief.unwrap_or_default() };
    let cfg = st.config.clone();
    match st.db.run(move |c| handoff::commit(c, &cfg, plan)).await {
        Ok(Some(moved)) => {
            emit::publish(&st, &moved);
            // Phòng nguồn nhận cùng ảnh chụp: `thread_id` khác đi nghĩa là đóng Dock đề xuất.
            st.runs.emit_to_thread(&id, "factory", json!(moved));
            reply(&st, moved, true).await
        }
        Ok(None) => { undo(wt, plan_copy).await; Ok(busy()) }
        Err(e) => { undo(wt, plan_copy).await; Err(e) }
    }
}

pub async fn list(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>)
    -> Result<Json<Vec<FactoryDispatchCard>>, AppError> {
    st.db.run(move |c| badge::dispatched(c, &id)).await.map(Json)
}
