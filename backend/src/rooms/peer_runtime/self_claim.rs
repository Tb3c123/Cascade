//! Máy Member tự nhận một Issue đang mở (không cần Agent) rồi chạy tại chỗ.
use super::job::{self, RunOpts, Started, Task};
use super::poller::{safe_id, url};
use super::watch::{self, Link};
use super::{http, room_of};
use crate::api::rooms::input::Input;
use crate::auth::middleware::AuthSession;
use crate::auth::unix_now;
use crate::db::rooms::{err, JoinedRoom};
use crate::error::AppError;
use crate::rooms::git_target::{directive, local_origin, GitTarget};
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct ClaimReq {
    joined_room_id: String,
    issue_id: String,
    #[serde(flatten)]
    opts: RunOpts,
}

async fn launch(st: &AppState, claim: &Value, opts: &RunOpts, cli: String, mode: String) -> Result<Started, AppError> {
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
        field("title"), field("description"), directive(&git, &code, &origin)
    );
    let title = format!("[{code}] {}", field("title"));
    job::start(st, Task { title, workspace_id: opts.workspace_id.clone(), cli, mode, remote: true }, prompt).await
}

async fn settle(st: AppState, room: JoinedRoom, base: String, code: String, run: Started) {
    let link = Link { base, token: room.peer_token.clone(), run };
    let done = watch::drive(st, link).await;
    let body = json!({ "channel_id": "", "body": watch::headline(&code, &done), "branch": done.branch, "commit_sha": done.commit_sha });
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
    let mut opts = req.opts;
    opts.workspace_id = opts.workspace_id.filter(|w| !w.is_empty()).or_else(|| room.local_workspace_id.clone());
    let (cli, mode) = opts.check(&st, "edit").await?;
    if !safe_id(&req.issue_id) {
        return Err(AppError::BadRequest("Mã Issue không hợp lệ.".into()));
    }
    let target = url(&room, &format!("issues/{}/self-claim", req.issue_id))?;
    let (status, claim) = http::call(&target, &room.peer_token, Some(json!({}))).await?;
    if status != 200 && status != 201 {
        return Err(http::host_error(status, &claim));
    }
    let host_run = claim["run"]["id"].as_str().filter(|r| safe_id(r))
        .ok_or_else(|| AppError::Internal("Host trả lượt chạy không hợp lệ.".into()))?.to_string();
    let base = url(&room, &format!("runs/{host_run}"))?;
    let run = match launch(&st, &claim, &opts, cli, mode).await {
        Ok(run) => run,
        Err(e) => {
            watch::report(&base, &room.peer_token, json!({ "status": "failed", "error": "Máy nhận không mở được lượt chạy." })).await;
            return Err(e);
        }
    };
    let (rid, room_id, tid) = (host_run, room.room_id.clone(), run.thread_id.clone());
    st.db.run(move |c| {
        let sql = "INSERT OR REPLACE INTO team_local_runs (run_id, room_ref, thread_id, content_hash, approved_at) VALUES (?1,?2,?3,'',?4)";
        c.execute(sql, params![rid, room_id, tid, unix_now()]).map_err(err)
    }).await?;
    let out = json!({ "thread_id": run.thread_id, "run_id": run.run_id, "issue": claim["issue"], "run": claim["run"] });
    let code = claim["issue"]["code"].as_str().unwrap_or("").to_string();
    tokio::spawn(settle(st, room, base, code, run));
    Ok((StatusCode::CREATED, Json(out)))
}
