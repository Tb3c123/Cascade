//! Internal sub-agent delegation endpoint: đồng bộ (mặc định) hoặc trả `job_id` ngay (`async`).
use super::delegate_worker::{self, Task};
use super::delegate_scope;
use super::internal_auth::check;
use crate::db::thread_repo::ThreadRow;
use crate::db::worker_repo::find_thread_by_workspace_role;
use crate::error::AppError;
use crate::factory::{bridge, repo};
use crate::roles::worker;
use crate::state::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

/// Trần của `wait_secs`.
const MAX_SYNC_SECS: u64 = 600;

#[derive(Deserialize)]
pub struct DelegateReq {
    pub cli: String,
    pub role: String,
    pub prompt: String,
    pub model: Option<String>,
    #[serde(default)]
    pub thread_id: String,
    #[serde(default)]
    pub run_id: String,
    #[serde(default)]
    pub message_id: String,
    pub execution_mode: Option<String>,
    pub cwd: Option<String>,
    #[serde(default)]
    pub workspace_id: String,
    pub tier: Option<String>,
    pub task_group: Option<String>,
    #[serde(default)]
    pub dispatch_depth: u32,
    #[serde(default, rename = "async")]
    pub async_mode: bool,
    /// Xem `delegate_scope`: bỏ trống = cả repo, `[]` = chỉ đọc.
    pub scope: Option<Vec<String>>,
    /// Lời gọi đồng bộ chờ tối đa bấy nhiêu giây rồi trả `running` kèm `job_id`; bỏ trống = chờ tới khi xong.
    pub wait_secs: Option<u64>,
}

pub async fn delegate_cli(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(mut req): Json<DelegateReq>,
) -> Result<Json<Value>, AppError> {
    check(&st, &headers)?;
    if req.dispatch_depth >= 1 {
        return Err(AppError::Forbidden("Không cho phép delegate lồng nhau ở phiên dispatch.".into()));
    }
    if let Some(scope) = &req.scope {
        delegate_scope::validate(scope)?;
        if scope.is_empty() {
            req.execution_mode = Some("plan".into());
        }
    }
    // Tách task: Dừng kill luôn MCP gọi vào đây, Axum hủy handler nhưng worker vẫn phải lưu trạng thái.
    tokio::spawn(start(st, req)).await.map_err(|e| AppError::Internal(format!("Worker bị gián đoạn: {e}")))?
}

async fn start(st: AppState, req: DelegateReq) -> Result<Json<Value>, AppError> {
    let parent = (!req.run_id.is_empty()).then(|| st.runs.get(&req.run_id)).flatten();
    let job = st.delegates.create(&req.thread_id)?;
    if parent.as_ref().is_some_and(|c| c.is_cancelled()) {
        return Ok(Json(json!({ "ok": false, "cancelled": true, "status": "cancelled", "worker_id": job.worker_id, "text": "Đã dừng theo yêu cầu." })));
    }
    // Không có lượt đang chạy thì không ai Dừng được worker chạy nền.
    if req.async_mode && !parent.as_ref().is_some_and(|c| !c.is_finished()) {
        return Err(AppError::Conflict("Giao việc song song cần lượt chat đang chạy.".into()));
    }
    // Dây chuyền đang mở luôn chạy worker mới để đi qua `roles.json`, router và quyền của vai.
    let tid = req.thread_id.clone();
    let factory = st.db.run(move |conn| repo::is_open(conn, &tid)).await?;
    let target = if factory { None } else { find_target(&st, &req).await? };
    let hold = st.delegates.scopes.hold(write_paths(&req, target.as_ref()), req.async_mode || req.scope.is_some())?;
    // Cổng Factory chặn (409) trước khi có worker nào chạy.
    let found = worker::lookup(&st, &derive_ws_id(&req), &req.role).await;
    let step = bridge::open(&st, bridge::Assign { thread_id: &req.thread_id, role: &req.role, item: found.as_ref(), cli: &req.cli,
        prompt: &req.prompt, worker_id: &job.worker_id, message_id: &req.message_id }).await?;
    if let Some(c) = &parent {
        c.attach_child(&job.channel);
    }
    // Cả job đồng bộ cũng vào sổ: để dừng riêng được, và chờ tiếp được khi lời gọi hết giờ.
    st.delegates.register(job.clone());
    let wait = req.wait_secs.map(|s| Duration::from_secs(s.min(MAX_SYNC_SECS)));
    let role = found.filter(|r| r.def.enabled);
    let task = Task { st: st.clone(), req, target, role, job: job.clone(), parent, hold, step };
    if !task.req.async_mode {
        let work = tokio::spawn(delegate_worker::supervise(task));
        let done = match wait {
            None => work.await,
            Some(limit) => match tokio::time::timeout(limit, work).await {
                Ok(done) => done,
                Err(_) => return Ok(Json(json!({ "status": "running", "job_id": job.id, "worker_id": job.worker_id }))),
            },
        };
        return done.map_err(|e| AppError::Internal(format!("Worker bị gián đoạn: {e}")))?.map(Json);
    }
    // Thẻ phải có trên lượt của Lead trước khi trả ID, để hết lượt hay Dừng đều thấy worker này.
    delegate_worker::announce(&task).await;
    tokio::spawn(delegate_worker::supervise(task));
    Ok(Json(json!({ "ok": true, "job_id": job.id, "worker_id": job.worker_id })))
}

async fn find_target(st: &AppState, req: &DelegateReq) -> Result<Option<ThreadRow>, AppError> {
    let ws_id = derive_ws_id(req);
    if ws_id.is_empty() || req.role.is_empty() {
        return Ok(None);
    }
    let (role, thread) = (req.role.clone(), req.thread_id.clone());
    st.db.run(move |conn| find_thread_by_workspace_role(conn, &ws_id, &role, &thread)).await
}

/// Cây mã mà worker sẽ ghi: thư mục của Thread đích nếu có, không thì `cwd` của người gọi.
fn write_paths(req: &DelegateReq, target: Option<&ThreadRow>) -> Vec<std::path::PathBuf> {
    let read_only = req.scope.as_ref().is_some_and(Vec::is_empty);
    let (cwd, mode) = match target {
        Some(t) => (t.workspace_path.as_deref(), t.execution_mode.as_str()),
        None => (req.cwd.as_deref(), req.execution_mode.as_deref().unwrap_or("auto")),
    };
    match cwd.filter(|c| !c.is_empty()) {
        Some(c) if !read_only && mode != "plan" => delegate_scope::write_paths(Path::new(c), req.scope.as_deref()),
        _ => Vec::new(),
    }
}

/// Workspace id from the request, or the lowercase last segment of `cwd`.
pub(super) fn derive_ws_id(req: &DelegateReq) -> String {
    if !req.workspace_id.is_empty() {
        return req.workspace_id.clone();
    }
    let cwd = req.cwd.as_deref().unwrap_or("");
    Path::new(cwd).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}
