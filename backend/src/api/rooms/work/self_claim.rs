//! Tự nhận Issue không cần Agent; người gọi là Host thì chạy luôn Thread tại chỗ.
use super::super::input::{new_id, Input};
use super::super::peer::Peer;
use super::super::posts::{self, MessageReq};
use super::{publish_issue, publish_run, watch};
use crate::auth::unix_now;
use crate::db::rooms::work::{self, claim, claim::Claimed, peer::LEASE_SECS, runs, runs::Run, Issue};
use crate::db::rooms::{self, local, Member, Message};
use crate::error::AppError;
use crate::rooms::git_target::{directive, head, local_origin};
use crate::rooms::issue_thread::{ensure_idle_host, Scope};
use crate::rooms::peer_runtime::job::{self, RunOpts, Task};
use crate::rooms::peer_runtime::watch::{headline, Done};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

const PROMPT_COMMENTS: usize = 20;

#[derive(Deserialize)]
pub struct ClaimReq {
    #[serde(default, alias = "content_hash")]
    expected_hash: Option<String>,
    #[serde(flatten)]
    opts: RunOpts,
}

fn prompt(issue: &Issue, comments: &[Message], git: &str) -> String {
    let mut out = format!("[Issue {}] {}\n\n## Mô tả\n{}\n", issue.code, issue.title, issue.description);
    for c in &comments[comments.len().saturating_sub(PROMPT_COMMENTS)..] {
        out.push_str(&format!("- {}: {}\n", c.sender_name, c.body));
    }
    out.push_str(git);
    out.push_str(&format!("\n\nLàm xong thì tóm tắt ngắn. Nếu có báo cáo, lưu tại .ai/REPORT-{}.html và nhắc đường dẫn đó.", issue.code));
    out
}

/// Chạy xong: `drive` chốt Run/Issue, sau đó báo một dòng vào kênh của Issue.
async fn follow(st: AppState, me: Member, run: Run, prompt: String, issue: Issue, cwd: String) {
    let (_, start) = head(&cwd).await;
    watch::drive(st.clone(), run.clone(), prompt).await;
    let (room, id) = (run.room_id.clone(), run.id.clone());
    let Ok(run) = st.db.run(move |c| runs::get(c, &room, &id)).await else { return };
    let (_, now) = head(&cwd).await;
    let done = Done {
        completed: run.status == "completed",
        summary: if run.error.is_empty() { run.summary } else { run.error },
        branch: run.branch,
        commit_sha: if now == start { String::new() } else { now },
    };
    let req = MessageReq {
        body: headline(&issue.code, &done), branch: Some(done.branch), commit_sha: Some(done.commit_sha),
        channel_id: Some(issue.channel_id), kind: Some("ai".into()), ..MessageReq::default()
    };
    if let Err(e) = posts::post(&st, me, req).await {
        tracing::warn!("Không báo được kết quả vào kênh: {e}");
    }
}

/// Mở Thread trên Host và trả mã Thread.
async fn launch(st: &AppState, me: Member, run: &mut Run, claimed: &Claimed, opts: RunOpts) -> Result<String, AppError> {
    let Claimed { issue, room, target, .. } = claimed;
    let (cli, mode) = opts.check(st, "auto").await?;
    let (rid, iid) = (run.room_id.clone(), run.issue_id.clone());
    let comments = st.db.run(move |c| rooms::messages::comments(c, &rid, &iid)).await?;
    // Chữ do máy khác viết (Issue hoặc bình luận) thì lượt không được cầm token và thư mục `shared`.
    let remote = issue.external_content || comments.iter().any(|m| m.member_id != me.id);
    let git = directive(&target.git, &room.id, &issue.code, &local_origin(st, opts.workspace_id.as_deref()).await);
    let text = prompt(issue, &comments, &git);
    let title = format!("[{}] {}", issue.code, issue.title);
    let scope = Scope { room_id: room.id.clone(), issue_id: run.issue_id.clone(), ..Scope::default() };
    let thread = job::open(st, Task { issue: Some(scope), title, workspace_id: opts.workspace_id, cli, mode, remote, base: target.git.git_base_branch.clone(), ..Task::default() }).await?;
    run.thread_id = thread.id.clone();
    run.branch = thread.worktree_branch.clone().unwrap_or_default();
    let row = run.clone();
    st.db.run(move |c| runs::save(c, &row)).await?;
    let cwd = thread.workspace_path.unwrap_or_default();
    tokio::spawn(follow(st.clone(), me, run.clone(), text, issue.clone(), cwd));
    Ok(thread.id)
}

pub async fn create(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((room_id, issue_id)): Path<(String, String)>,
    Input(req): Input<ClaimReq>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let ClaimReq { expected_hash, mut opts } = req;
    let host = me.role == "host";
    let rid = room_id.clone();
    let room = st.db.run(move |c| rooms::get_room(c, &rid)).await?;
    if host {
        // Issue có dự án: chỉ dùng thư mục đã map, bỏ qua `workspace_id` gửi kèm; thiếu map thì dừng ở đây.
        let (rid, iid) = (room_id.clone(), issue_id.clone());
        let mapped = st.db.run(move |c| {
            let project = work::get(c, &rid, &iid)?.project_id;
            (!project.is_empty()).then(|| local::require_workspace(c, "", &rid, &project)).transpose()
        }).await?;
        opts.workspace_id = mapped.or_else(|| opts.workspace_id.filter(|w| !w.is_empty()).or_else(|| room.workspace_id.clone()));
        opts.check(&st, "auto").await?;
        ensure_idle_host(&st, &room_id, &issue_id, opts.workspace_id.as_deref()).await?;
    }
    let now = unix_now();
    let mut run = Run {
        id: new_id("tr")?, issue_id, room_id, requested_by: me.display_name.clone(), status: "running".into(),
        progress_json: "[]".into(), created_at: now, started_at: Some(now), lease_until: (!host).then_some(now + LEASE_SECS),
        ..Run::default()
    };
    let (who, row) = (me.clone(), run.clone());
    // Dùng Git Target và thư mục đọc trong transaction để lời giao việc đúng bản vừa so hash.
    let claimed = st.db.run(move |c| claim::self_claim(c, &who, &row, expected_hash.as_deref())).await?;
    if claimed.workspace.is_some() {
        opts.workspace_id = claimed.workspace.clone();
    }
    let mut thread_id = String::new();
    if host {
        match launch(&st, me, &mut run, &claimed, opts).await {
            Ok(id) => thread_id = id,
            Err(e) => {
                let row = run.clone();
                let issue = st.db.run(move |c| claim::release(c, &row)).await?;
                publish_issue(&st, &issue);
                return Err(e);
            }
        }
    }
    publish_issue(&st, &claimed.issue);
    publish_run(&st, &run);
    let out = json!({ "issue": claimed.issue, "run": run, "thread_id": thread_id, "git": claimed.target.git });
    Ok((StatusCode::CREATED, Json(out)))
}
