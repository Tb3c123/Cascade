//! Route worktree của chat: gộp nhánh, xem tiến độ chuẩn bị và thử lại.
use super::{prepare, state, store};
use crate::auth::middleware::AuthSession;
use crate::db::thread_repo;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/threads/:id/merge", post(super::api::merge_thread))
        .route("/api/threads/:id/worktree", get(status))
        .route("/api/threads/:id/worktree/retry", post(retry))
}

const NONE: &str = "Chat này không làm trên nhánh riêng.";

async fn read(st: &AppState, id: String) -> Result<Json<state::Status>, AppError> {
    let found = st.db.run(move |c| state::status(c, &id)).await?;
    found.map(Json).ok_or_else(|| AppError::NotFound(NONE.into()))
}

async fn status(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Result<Json<state::Status>, AppError> {
    read(&st, id).await
}

async fn retry(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Result<Json<state::Status>, AppError> {
    let tid = id.clone();
    let job = st.db.run(move |c| {
        let claimed = store::claim_retry(c, &tid)?;
        let wt = store::get(c, &tid)?.ok_or_else(|| AppError::NotFound(NONE.into()))?;
        let Some((attempt, base_sha)) = claimed else {
            return Err(AppError::Conflict("Chỉ thử lại được khi tạo nhánh riêng thất bại.".into()));
        };
        let remote = thread_repo::get_thread(c, &tid)?.is_some_and(|t| t.is_remote_run);
        Ok(prepare::Job { wt, base_sha, attempt, remote })
    }).await?;
    let out = read(&st, id).await?;
    tokio::spawn(prepare::run_job(st, job));
    Ok(out)
}
