//! Nối worktree vào các route chat: tạo chat, xóa chat, xóa dự án và nút "Gộp vào main".
use super::{ops, state, store::{self, Worktree}};
use crate::auth::{middleware::AuthSession, unix_now};
use crate::db::{cli_session_repo, thread_repo::{self, ThreadRow}};
use crate::error::AppError;
use crate::runner::agy_project;
use crate::state::AppState;
use crate::workspace::kanboard_notify::spawn_kb_comment;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;
use std::path::PathBuf;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, AppError> {
    tokio::task::spawn_blocking(f).await.map_err(|e| AppError::Internal(format!("worktree: {e}")))
}

/// Lưu thread; `want` thì tạo worktree trước và cho CLI chạy trong đó. Lưu lỗi thì gỡ worktree vừa tạo.
pub async fn create_with(st: &AppState, mut row: ThreadRow, want: bool, base_branch: Option<String>) -> Result<ThreadRow, AppError> {
    let mut wt = None;
    if want {
        let ws = row.workspace_id.clone()
            .ok_or_else(|| AppError::BadRequest("Chat tự do không thuộc dự án nên không làm trên nhánh riêng được.".into()))?;
        let repo = PathBuf::from(row.workspace_path.clone().unwrap_or_default());
        let root = st.config.data_dir.join("worktrees");
        let (id, title, r) = (row.id.clone(), row.title.clone(), repo.clone());
        let remote = row.is_remote_run;
        let made = blocking(move || {
            let start = base_branch.and_then(|b| crate::rooms::git_target::start_point(&r, &b));
            ops::create(&r, &root, &ws, &id, &title, start.as_deref(), remote)
        }).await?.map_err(AppError::BadRequest)?;
        row.workspace_path = Some(made.path.to_string_lossy().into_owned());
        row.worktree_branch = Some(made.branch.clone());
        wt = Some(Worktree {
            thread_id: row.id.clone(), repo_path: repo.to_string_lossy().into_owned(),
            path: made.path.to_string_lossy().into_owned(), branch: made.branch, base_ref: made.base_ref,
        });
    }
    let (to_save, w) = (row.clone(), wt.clone());
    let saved = st.db.run(move |conn| {
        thread_repo::create_thread(conn, &to_save)?;
        w.map_or(Ok(()), |w| store::insert(conn, &w, unix_now()))
    }).await;
    if let (Err(_), Some(w)) = (&saved, wt) {
        let _ = blocking(move || ops::remove(w.repo_path.as_ref(), w.path.as_ref(), &w.branch, true)).await;
    }
    saved.map(|_| row)
}

/// Đọc worktree trước khi xóa chat; chưa được phép bỏ nhánh mà còn việc chưa gộp thì từ chối (409).
pub async fn before_delete(st: &AppState, id: &str, discard: bool) -> Result<Option<Worktree>, AppError> {
    let t = id.to_string();
    let found = st.db.run(move |c| Ok((store::get(c, &t)?, state::status(c, &t)?))).await?;
    let (Some(w), status) = found else { return Ok(None) };
    // Đang tạo hoặc tạo hỏng: chưa lượt nào chạy trong đó nên không có việc để mất.
    if !discard && status.is_none_or(|s| s.state == "ready") {
        let w2 = w.clone();
        blocking(move || ops::safe_to_drop(w2.repo_path.as_ref(), w2.path.as_ref(), &w2.branch, &w2.base_ref)).await?
            .map_err(|why| AppError::Conflict(format!("{why} Xóa chat sẽ xóa luôn nhánh này.")))?;
    }
    Ok(Some(w))
}

async fn drop_worktree(st: &AppState, w: Worktree, drop_branch: bool) -> bool {
    if crate::storage::protect::check_worktree(w.path.as_ref(), Some(&w.branch)).is_err() { return false; }
    agy_project::remove_project(&st.config, w.path.as_ref());
    blocking(move || ops::remove(w.repo_path.as_ref(), w.path.as_ref(), &w.branch, drop_branch).is_ok()).await.unwrap_or(false)
}

/// Sau khi đã xóa chat: gỡ worktree và nhánh.
pub async fn remove_after(st: &AppState, w: Option<Worktree>) -> bool {
    match w {
        Some(w) => drop_worktree(st, w, true).await,
        None => false,
    }
}

/// Dùng khi xóa dự án: còn nhánh đang tạo thì từ chối (409).
pub async fn list_for_workspace(st: &AppState, ws_id: &str) -> Result<Vec<Worktree>, AppError> {
    let ws = ws_id.to_string();
    st.db.run(move |c| {
        state::ensure_none_preparing(c, &ws)?;
        store::by_workspace(c, &ws)
    }).await
}

/// Xóa dự án: gỡ thư mục worktree nhưng giữ nhánh, để việc chưa gộp vẫn còn trong git.
pub async fn remove_all(st: &AppState, list: Vec<Worktree>) {
    for w in list {
        drop_worktree(st, w, false).await;
    }
}

pub async fn merge_thread(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
) -> Result<Response, AppError> {
    let (w, task) = st.db.run(move |c| {
        if cli_session_repo::has_active_run(c, &id)? {
            return Err(AppError::Conflict("Chat đang chạy, chờ xong lượt rồi hãy gộp.".into()));
        }
        state::ensure_ready(c, &id)?;
        let w = store::get(c, &id)?.ok_or_else(|| AppError::NotFound("Chat này không làm trên nhánh riêng.".into()))?;
        Ok((w, thread_repo::get_thread(c, &id)?.and_then(|t| t.kanboard_task_id)))
    }).await?;
    let w2 = w.clone();
    match blocking(move || ops::merge(w2.repo_path.as_ref(), w2.path.as_ref(), &w2.branch, &w2.base_ref)).await? {
        Ok(result) => {
            if let Some(task_id) = task.filter(|_| result != "nothing") {
                let note = format!("Đã gộp nhánh {} vào {} ({result}).", w.branch, w.base_ref);
                spawn_kb_comment(st.config.clone(), task_id, note);
            }
            Ok(Json(json!({ "result": result, "branch": w.branch, "base_ref": w.base_ref })).into_response())
        }
        Err(ops::MergeError::Blocked(why)) => Err(AppError::Conflict(why)),
        Err(ops::MergeError::Conflict { files, base_ref, pushed, message }) => {
            // FE đọc `message` làm nội dung `ApiError`; `error` giữ cho nơi chỉ đọc trường này.
            let body = json!({ "code": "merge_conflict", "error": message, "message": message,
                "files": files, "base_ref": base_ref, "pushed": pushed });
            Ok((StatusCode::CONFLICT, Json(body)).into_response())
        }
    }
}
