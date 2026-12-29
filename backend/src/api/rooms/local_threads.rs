//! Chỉ đọc: các chat trên máy này của một Issue. Không mở CORS, không gửi mã chat đi máy khác.
use crate::auth::middleware::AuthSession;
use crate::db::cli_session_repo::has_active_run;
use crate::db::rooms::issue_threads;
use crate::db::thread_repo;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct IssueQuery {
    /// Rỗng = phòng do máy này làm Host.
    #[serde(default)]
    host_url: String,
    room_id: String,
    issue_id: String,
}

pub async fn list(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<IssueQuery>,
) -> Result<Json<Value>, AppError> {
    let items = st.db.run(move |c| {
        issue_threads::list_by_issue(c, &q.host_url, &q.room_id, &q.issue_id)?
            .into_iter()
            .map(|r| {
                let updated_at = thread_repo::get_thread(c, &r.thread_id)?.map_or(r.created_at, |t| t.updated_at);
                Ok(json!({
                    "thread_id": r.thread_id, "agent_id": r.key.agent_id, "is_remote_run": r.key.is_remote_run,
                    "is_current": r.is_current, "busy": has_active_run(c, &r.thread_id)?,
                    "done_at": r.done_at, "updated_at": updated_at,
                }))
            })
            .collect::<Result<Vec<_>, AppError>>()
    }).await?;
    Ok(Json(json!({ "items": items })))
}
