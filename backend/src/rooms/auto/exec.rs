//! Chạy một lượt lập kế hoạch chỉ đọc đã giữ chỗ, kiểm Git trước/sau rồi giữ kế hoạch trên máy này.
use super::source::{self, Source};
use super::close::{close, End};
use super::{ledger, Key};
use crate::api::rooms::input::new_id;
use crate::api::rooms::work::settle::outcome;
use crate::auth::{sha256_hex, unix_now};
use crate::error::AppError;
use crate::orchestrator::turn_start::{start_turn, TurnReq};
use crate::rooms::image_note;
use crate::rooms::peer_runtime::job::{self, Record, Started, Task};
use crate::rooms::peer_runtime::ping_store::PeerPing;
use crate::rooms::peer_runtime::watch::{self, Link};
use crate::state::AppState;
use crate::worktree::git;
use std::path::PathBuf;
use std::time::Duration;

const TIME_LIMIT: Duration = Duration::from_secs(900);

fn failed(why: &str) -> End {
    End::Failed { why: why.into(), quota: false }
}

/// `(HEAD, git status --porcelain)`.
pub(crate) async fn git_state(cwd: &str) -> Option<(String, String)> {
    let dir = PathBuf::from(cwd);
    tokio::task::spawn_blocking(move || {
        let head = git::run(&dir, &["rev-parse", "HEAD"]).ok()?;
        Some((head, git::run(&dir, &["status", "--porcelain", "--untracked-files=all"]).ok()?))
    })
    .await
    .ok()
    .flatten()
}

fn prompt(p: &PeerPing, images: usize) -> String {
    format!(
        "[Ping phòng {}] {} nhắn cho máy này:\n\n{}{}\n\n\
         Chủ máy đang đi vắng nên lượt này CHỈ ĐỌC: đọc mã rồi lập kế hoạch ngắn gọn (tệp cần sửa, các bước, rủi ro, câu cần hỏi). \
         Không sửa tệp, không chạy lệnh. Chủ máy sẽ đọc kế hoạch và quyết định có làm hay không.",
        p.room_name, p.sender_name, p.body, image_note(images)
    )
}

/// Gắn phiên/lượt vào sổ để Kill Switch dừng được; `false` = đã bị dừng.
async fn attach(st: &AppState, p: &PeerPing, thread_id: &str, run_id: &str) -> Result<bool, AppError> {
    let (p, t, r) = (p.clone(), thread_id.to_string(), run_id.to_string());
    st.db.run(move |c| ledger::attach_run(c, Key::of(&p), &t, &r)).await
}

async fn follow(st: &AppState, thread_id: &str, run: Started) -> bool {
    let run_id = run.run_id.clone();
    let drive = watch::drive(st.clone(), Link { base: String::new(), token: String::new(), run });
    tokio::pin!(drive);
    tokio::select! {
        _ = &mut drive => false,
        _ = tokio::time::sleep(TIME_LIMIT) => {
            st.runs.stop(thread_id, &run_id);
            drive.await;
            true
        }
    }
}

async fn plan(st: &AppState, p: &PeerPing, src: &Source, thread_id: &mut String) -> Result<End, AppError> {
    let task = Task {
        title: format!("[Kế hoạch] {}", p.body.lines().next().unwrap_or("")), workspace_id: src.workspace_id.clone(),
        cli: "claude".into(), mode: "plan".into(), remote: true, ping: true, base: src.git.git_base_branch.clone(),
        ..Task::default()
    };
    let record = Record {
        key: new_id("pa")?, room_ref: p.room_id.clone(), agent_id: String::new(),
        content_hash: src.git.content_hash("ping", &p.room_id, &p.msg_id, "", &p.body, ""),
    };
    let thread = job::prepare(st, task, record).await?;
    *thread_id = thread.id.clone();
    let cwd = thread.workspace_path.clone().unwrap_or_default();
    if thread.worktree_branch.is_none() { return Ok(failed("Không tạo được worktree riêng.")); }
    if !attach(st, p, &thread.id, "").await? { return Ok(End::Stopped); }
    let Some(before) = git_state(&cwd).await else { return Ok(failed("Không đọc được trạng thái Git.")) };
    let req = TurnReq { content: prompt(p, src.images), strict_read_only: true, auto_failover: Some(false), ..TurnReq::default() };
    let turn = start_turn(st.clone(), thread.id.clone(), req).await?;
    if !attach(st, p, &thread.id, &turn.run_id).await? { st.runs.stop(&thread.id, &turn.run_id); }
    let run = Started { thread_id: thread.id.clone(), run_id: turn.run_id.clone(), branch: String::new(), start_head: before.0.clone() };
    let timed_out = follow(st, &thread.id, run).await;
    if git_state(&cwd).await.as_ref() != Some(&before) {
        return Ok(failed("Lượt chỉ đọc đã làm thay đổi Git của worktree."));
    }
    if timed_out { return Ok(failed("Quá 15 phút.")); }
    let (content, status, _) = outcome(st, &thread.id, &turn.run_id).await?;
    let text = content.rsplit("[/CASCADE_THINKING]").next().unwrap_or("").split("[CASCADE_").next().unwrap_or("").trim();
    Ok(match status.as_str() {
        "cancelled" => End::Stopped,
        "complete" if !text.is_empty() => {
            End::Ready { hash: sha256_hex(&format!("{}|{}|{text}", p.msg_id, before.0)), head: before.0 }
        }
        _ => {
            let quota = st.quota.get_all(&st.db, &st.config, false).await.unwrap_or_default()
                .iter().any(|q| q.cli == "claude" && q.cooldown_until.is_some_and(|u| u > unix_now()));
            End::Failed { why: "CLI không lập được kế hoạch.".into(), quota }
        }
    })
}

pub(crate) async fn run(st: AppState, ping: PeerPing, src: Source) {
    let mut thread_id = String::new();
    let end = plan(&st, &ping, &src, &mut thread_id).await.unwrap_or_else(|e| failed(&e.to_string()));
    match close(&st, &ping, thread_id, end).await {
        Ok((hold, paused)) => {
            source::announce(&st, &ping, "acked", hold).await;
            if let Some(p) = paused {
                if let Err(e) = crate::api::rooms::presence::sync_hosts(&st, &p).await {
                    tracing::warn!("Không báo được trạng thái tạm dừng: {e}");
                }
            }
        }
        Err(e) => tracing::warn!("Không chốt được lượt tự động: {e}"),
    }
}
