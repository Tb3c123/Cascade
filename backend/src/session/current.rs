//! API nội bộ cho bộ giao việc: dự án + vai trò này đang dùng phiên CLI nào.

use crate::db::{cli_session_repo, worker_repo};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct CurrentQuery {
    pub workspace_id: String,
    pub role: String,
    pub cli: String,
    /// Thread đang gọi, để không tự trỏ về chính nó.
    #[serde(default)]
    pub exclude: String,
}

/// `found: false` = Cascade không có chat nào cho vai trò đó. `native_id: null` = có chat nhưng CLI này chưa mở phiên.
pub async fn current_session(
    State(st): State<AppState>, headers: HeaderMap, Query(q): Query<CurrentQuery>,
) -> Result<Json<Value>, AppError> {
    let tok = headers.get("x-internal-token").and_then(|v| v.to_str().ok()).unwrap_or("");
    if tok != st.internal_token {
        return Err(AppError::Unauthorized("Invalid internal token".into()));
    }
    st.db.run(move |conn| {
        let Some(t) = worker_repo::find_thread_by_workspace_role(conn, &q.workspace_id, &q.role, &q.exclude)? else {
            return Ok(Json(json!({ "found": false })));
        };
        let native = cli_session_repo::list_cli_sessions(conn, &t.id)?.into_iter().find(|s| s.cli == q.cli).map(|s| s.native_id);
        let running = cli_session_repo::has_active_run(conn, &t.id)?;
        Ok(Json(json!({ "found": true, "thread_id": t.id, "title": t.title, "native_id": native, "running": running })))
    }).await
}
