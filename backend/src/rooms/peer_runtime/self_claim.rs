//! Máy Member tự nhận một Issue đang mở (không cần Agent) rồi chạy tại chỗ.
use super::job::{self, Record, RunOpts, Started, Task};
use super::poller::{safe_id, url};
use super::watch::{self, Link};
use super::{http, room_of};
use crate::api::rooms::input::Input;
use crate::auth::middleware::AuthSession;
use crate::db::rooms::{local, JoinedRoom};
use crate::error::AppError;
use crate::rooms::git_target::{directive, local_origin, GitTarget, Seen};
use crate::rooms::issue_thread::{ensure_idle, Scope};
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct ClaimReq {
    joined_room_id: String,
    issue_id: String,
    /// Bản Issue + Git Target người dùng đang xem; thiếu (giao diện cũ) thì không so.
    #[serde(default)]
    seen: Option<Seen>,
    #[serde(flatten)]
    opts: RunOpts,
}

async fn launch(st: &AppState, scope: Scope, claim: &Value, opts: &RunOpts, cli: String, mode: String, record: Record) -> Result<Started, AppError> {
    let room_id = scope.room_id.clone();
    let field = |k: &str| claim["issue"][k].as_str().unwrap_or("").to_string();
    let code = field("code");
    if !safe_id(&code) {
        return Err(AppError::BadRequest("Mã Issue do Host gửi không hợp lệ.".into()));
    }
    let git = GitTarget::deserialize(&claim["git"]).unwrap_or_default();
    let origin = local_origin(st, opts.workspace_id.as_deref()).await;
    let prompt = format!(
        "[Issue {code}] {}\nMáy này tự nhận việc từ phòng nhóm.\n\n## Mô tả\n{}{}\n\n\
         Làm xong thì tóm tắt ngắn. Nếu có báo cáo, lưu tại .ai/REPORT-{code}.html và nhắc đường dẫn đó.",
        field("title"), field("description"), directive(&git, &room_id, &code, &origin)
    );
    let title = format!("[{code}] {}", field("title"));
    let task = Task { title, workspace_id: opts.workspace_id.clone(), cli, mode, remote: true, base: git.git_base_branch, issue: Some(scope), ..Task::default() };
    job::start(st, task, record, prompt).await
}

/// `issue` là bản Host trả lúc nhận việc; kết quả báo về đúng kênh của nó.
async fn settle(st: AppState, room: JoinedRoom, base: String, issue: Value, run: Started) {
    let link = Link { base, token: room.peer_token.clone(), run };
    let done = watch::drive(st, link).await;
    let field = |k: &str| issue[k].as_str().unwrap_or("");
    let body = json!({
        "channel_id": field("channel_id"), "body": watch::headline(field("code"), &done),
        "branch": done.branch, "commit_sha": done.commit_sha, "kind": "ai",
    });
    if let Ok(target) = url(&room, "messages") {
        watch::deliver(&target, &room.peer_token, body).await;
    }
}

pub async fn create(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Input(req): Input<ClaimReq>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let room = room_of(&st, &req.joined_room_id).await?;
    if !safe_id(&req.issue_id) {
        return Err(AppError::BadRequest("Mã Issue không hợp lệ.".into()));
    }
    let project = req.seen.as_ref().map(|s| s.project_id.clone()).unwrap_or_default();
    let mut opts = req.opts;
    // Issue thuộc dự án: chỉ chạy trong thư mục đã map, kiểm trước khi giữ việc trên Host.
    opts.workspace_id = if project.is_empty() {
        opts.workspace_id.filter(|w| !w.is_empty()).or_else(|| room.local_workspace_id.clone())
    } else {
        let (host, rid, pid) = (room.host_url.clone(), room.room_id.clone(), project.clone());
        Some(st.db.run(move |c| local::require_workspace(c, &host, &rid, &pid)).await?)
    };
    let (cli, mode) = opts.check(&st, "edit").await?;
    // Chat của Issue đang bận thì dừng trước khi giữ việc trên Host.
    let scope = Scope { host_url: room.host_url.clone(), room_id: room.room_id.clone(), issue_id: req.issue_id.clone(), agent_id: String::new() };
    ensure_idle(&st, &scope, opts.workspace_id.as_deref(), true).await?;
    let expected = req.seen.map(|s| s.content_hash("issue", &room.room_id, &req.issue_id));
    let target = url(&room, &format!("issues/{}/self-claim", req.issue_id))?;
    let (status, claim) = http::call(&target, &room.peer_token, Some(json!({ "expected_hash": expected }))).await?;
    if status != 200 && status != 201 {
        return Err(http::host_error(status, &claim));
    }
    let host_run = claim["run"]["id"].as_str().filter(|r| safe_id(r))
        .ok_or_else(|| AppError::Internal("Host trả lượt chạy không hợp lệ.".into()))?.to_string();
    let base = url(&room, &format!("runs/{host_run}"))?;
    // Luôn kiểm lại dự án và nội dung nhận được: Host cũ bỏ qua `expected_hash`, giao diện cũ không gửi `seen`.
    let field = |k: &str| claim["issue"][k].as_str().unwrap_or("");
    let git = GitTarget::deserialize(&claim["git"]).unwrap_or_default();
    let got = git.content_hash("issue", &room.room_id, &req.issue_id, field("title"), field("description"), field("project_id"));
    if field("project_id") != project || expected.is_some_and(|h| h != got) {
        let note = json!({ "status": "cancelled", "error": "Nội dung Issue thay đổi sau khi máy nhận đã đọc." });
        watch::report(&base, &room.peer_token, note).await;
        return Err(AppError::Conflict("Nội dung Issue hoặc Git của phòng đã thay đổi, hãy tải lại rồi nhận việc.".into()));
    }
    let record = Record { key: host_run, room_ref: room.room_id.clone(), content_hash: got, agent_id: String::new() };
    let run = match launch(&st, scope, &claim, &opts, cli, mode, record).await {
        Ok(run) => run,
        Err(e) => {
            watch::report(&base, &room.peer_token, json!({ "status": "failed", "error": "Máy nhận không mở được lượt chạy." })).await;
            return Err(e);
        }
    };
    let out = json!({ "thread_id": run.thread_id, "run_id": run.run_id, "issue": claim["issue"], "run": claim["run"] });
    tokio::spawn(settle(st, room, base, claim["issue"].clone(), run));
    Ok((StatusCode::CREATED, Json(out)))
}
