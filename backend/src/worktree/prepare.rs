//! Tạo worktree chạy nền cho chat mở từ REST; xong thì tự gửi tin đang chờ.
use super::{git, ops, state, store::{self, Worktree}};
use crate::auth::unix_now;
use crate::db::thread_repo::{self, ThreadRow};
use crate::error::AppError;
use crate::orchestrator::turn_start::{start_turn, TurnReq};
use crate::state::AppState;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Job {
    pub wt: Worktree,
    pub base_sha: String,
    pub attempt: i64,
    pub remote: bool,
}

/// Kiểm tra kho và lưu chat ở trạng thái `preparing` với đường dẫn worktree dự kiến (không bao giờ là kho chính).
pub async fn register(st: &AppState, mut row: ThreadRow) -> Result<(ThreadRow, Job), AppError> {
    let ws = row.workspace_id.clone()
        .ok_or_else(|| AppError::BadRequest("Chat tự do không thuộc dự án nên không làm trên nhánh riêng được.".into()))?;
    let repo = PathBuf::from(row.workspace_path.clone().unwrap_or_default());
    let root = st.config.data_dir.join("worktrees");
    let (r, id, title) = (repo.clone(), row.id.clone(), row.title.clone());
    let plan = tokio::task::spawn_blocking(move || ops::plan(&r, &root, &ws, &id, &title)).await
        .map_err(|e| AppError::Internal(format!("worktree: {e}")))?.map_err(AppError::BadRequest)?;
    let path = plan.path.to_string_lossy().into_owned();
    row.workspace_path = Some(path.clone());
    row.worktree_branch = Some(plan.branch.clone());
    let wt = Worktree {
        thread_id: row.id.clone(), repo_path: repo.to_string_lossy().into_owned(),
        path, branch: plan.branch, base_ref: plan.base_ref,
    };
    let job = Job { wt, base_sha: plan.base_sha, attempt: 1, remote: row.is_remote_run };
    let (to_save, j) = (row.clone(), job.clone());
    st.db.run(move |conn| {
        let tx = conn.unchecked_transaction().map_err(|e| AppError::Internal(format!("tạo chat: {e}")))?;
        thread_repo::create_thread(&tx, &to_save)?;
        store::insert_preparing(&tx, &j.wt, &j.base_sha, unix_now())?;
        tx.commit().map_err(|e| AppError::Internal(format!("tạo chat: {e}")))
    }).await?;
    Ok((row, job))
}

pub async fn create_background(st: &AppState, row: ThreadRow) -> Result<ThreadRow, AppError> {
    let (row, job) = register(st, row).await?;
    tokio::spawn(run_job(st.clone(), job));
    Ok(row)
}

/// Dọn phần sót của lần tạo hỏng. Chỉ xóa nhánh khi nó chưa có commit riêng.
fn discard(job: &Job) {
    let (repo, path) = (Path::new(&job.wt.repo_path), Path::new(&job.wt.path));
    if crate::storage::protect::check_worktree(path, Some(&job.wt.branch)).is_err() { return; }
    let lock = state::repo_lock(repo);
    let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
    let _ = git::run(repo, &["worktree", "remove", "-f", "-f", &job.wt.path]);
    if path.exists() {
        let _ = std::fs::remove_dir_all(path);
    }
    if git::run(repo, &["rev-parse", "--verify", "-q", &format!("refs/heads/{}", job.wt.branch)]).is_ok_and(|tip| tip == job.base_sha) {
        let _ = git::run(repo, &["branch", "-D", &job.wt.branch]);
    }
}

fn build(st: &AppState, job: &Job, rt: &tokio::runtime::Handle) -> Result<(), String> {
    if job.attempt > 1 {
        discard(job);
    }
    let w = &job.wt;
    let plan = ops::Plan { path: w.path.clone().into(), branch: w.branch.clone(), base_ref: w.base_ref.clone(), base_sha: job.base_sha.clone() };
    ops::add(w.repo_path.as_ref(), &plan, &job.base_sha, job.remote, || {
        let (id, attempt) = (w.thread_id.clone(), job.attempt);
        let _ = rt.block_on(st.db.run(move |c| state::set_step(c, &id, attempt, "share")));
    })
}

pub async fn run_job(st: AppState, job: Job) {
    let (s, j, rt) = (st.clone(), job.clone(), tokio::runtime::Handle::current());
    let built = tokio::task::spawn_blocking(move || build(&s, &j, &rt)).await
        .unwrap_or_else(|e| Err(format!("tiến trình tạo nhánh bị lỗi: {e}")));
    let (id, attempt, why) = (job.wt.thread_id.clone(), job.attempt, built.clone().err());
    match st.db.run(move |c| state::finish(c, &id, attempt, why.as_deref())).await {
        // Chat đã bị xóa giữa chừng: không ai còn sở hữu worktree này.
        Ok(0) => {
            let _ = tokio::task::spawn_blocking(move || match built {
                Ok(()) => { let _ = ops::remove(job.wt.repo_path.as_ref(), job.wt.path.as_ref(), &job.wt.branch, true); }
                Err(_) => discard(&job),
            }).await;
        }
        Ok(_) if built.is_ok() => send_pending(&st, &job.wt.thread_id).await,
        Ok(_) => tracing::warn!("Tạo nhánh riêng lỗi ({}): {}", job.wt.thread_id, built.err().unwrap_or_default()),
        Err(e) => tracing::error!("Không ghi được trạng thái nhánh riêng: {e}"),
    }
}

/// `start_turn` tự xóa tin chờ khi mở lượt thành công; lỗi thì giữ để người dùng gửi lại.
async fn send_pending(st: &AppState, id: &str) {
    let tid = id.to_string();
    let Ok(Some(raw)) = st.db.run(move |c| state::pending(c, &tid)).await else { return };
    let sent = match serde_json::from_str::<TurnReq>(&raw) {
        Ok(req) => start_turn(st.clone(), id.to_string(), req).await.map(|_| ()),
        Err(e) => Err(AppError::Internal(format!("tin chờ hỏng: {e}"))),
    };
    if let Err(e) = sent {
        tracing::warn!("Không tự gửi được tin chờ ({id}): {e}");
        let (tid, why) = (id.to_string(), format!("Không tự gửi được tin chờ: {e}"));
        let _ = st.db.run(move |c| state::note_send_error(c, &tid, &why)).await;
    }
}

/// Gửi tin từ REST: đang chuẩn bị nhánh thì giữ làm tin chờ.
pub async fn send(st: AppState, id: String, req: TurnReq) -> Result<Value, AppError> {
    if !req.content.trim().is_empty() {
        let raw = serde_json::to_string(&req).map_err(|e| AppError::Internal(format!("tin chờ: {e}")))?;
        let tid = id.clone();
        if st.db.run(move |c| state::queue(c, &tid, &raw)).await? {
            return Ok(json!({ "queued": true, "worktree_state": "preparing" }));
        }
    }
    Ok(json!(start_turn(st, id, req).await?))
}
