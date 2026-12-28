//! API nội bộ: bộ giao việc báo hội thoại nó vừa mở, để Cascade dùng tiếp thay vì mở thêm cái thứ hai.

use crate::api::integrations::init_project::new_thread;
use crate::auth::unix_now;
use crate::db::{cli_session_repo, ledger_repo, thread_repo, worker_repo};
use crate::error::AppError;
use crate::session::store;
use crate::state::AppState;
use crate::workspace::discovery::discover_with_linked;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct ReportReq {
    pub workspace_id: String,
    pub role: String,
    pub cli: String,
    pub native_id: String,
    /// Thread đang gọi: hội thoại giao cho người khác không được gắn vào nó.
    #[serde(default)]
    pub exclude: String,
}

fn skipped(reason: &str) -> Value {
    json!({ "ok": true, "linked": false, "created": false, "reason": reason })
}

/// Không bao giờ ghi đè phiên đang gắn. Chỉ tạo chat khi dự án chưa có chat nào.
pub async fn report_session(
    State(st): State<AppState>, headers: HeaderMap, Json(req): Json<ReportReq>,
) -> Result<Json<Value>, AppError> {
    let tok = headers.get("x-internal-token").and_then(|v| v.to_str().ok()).unwrap_or("");
    if tok != st.internal_token {
        return Err(AppError::Unauthorized("Invalid internal token".into()));
    }
    let id_ok = req.native_id.len() >= 8 && req.native_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !id_ok || req.role.trim().is_empty() || !matches!(req.cli.as_str(), "agy" | "claude" | "codex") {
        return Err(AppError::BadRequest("Thiếu vai trò, CLI không hợp lệ hoặc mã hội thoại sai dạng.".into()));
    }
    let linked = st.db.run(crate::storage::linked_ws::list).await?;
    let Some(ws) = discover_with_linked(&st.config.workspace_root, &linked)?.into_iter()
        .find(|w| w.kind != "root" && w.id.eq_ignore_ascii_case(req.workspace_id.trim())) else {
        return Ok(Json(skipped("unknown_project")));
    };
    let role = worker_repo::canonical_role(&req.role);
    let label = if role == "dev-pm-lead" { "Lead" } else { role.as_str() };
    let fresh = new_thread(ws.id.clone(), &ws.dir, format!("[{}] {label}", ws.name), role.clone())?;
    st.db.run(move |conn| {
        let tx = conn.unchecked_transaction().map_err(|e| AppError::Internal(format!("report session: {e}")))?;
        let out = link(&tx, &req, fresh)?;
        tx.commit().map_err(|e| AppError::Internal(format!("report session: {e}")))?;
        Ok(Json(out))
    }).await
}

fn link(conn: &Connection, req: &ReportReq, fresh: thread_repo::ThreadRow) -> Result<Value, AppError> {
    if let Some(l) = ledger_repo::links(conn)?.get(&(req.cli.clone(), req.native_id.clone())) {
        return Ok(json!({ "ok": true, "linked": true, "created": false, "thread_id": l.thread_id }));
    }
    let ws = fresh.workspace_id.clone().unwrap_or_default();
    let found = worker_repo::find_thread_by_workspace_role(conn, &ws, &req.role, &req.exclude)?;
    let created = found.is_none();
    let id = match found {
        Some(t) => {
            if cli_session_repo::list_cli_sessions(conn, &t.id)?.iter().any(|s| s.cli == req.cli) {
                return Ok(skipped("occupied"));
            }
            // Lượt đang chạy có thể sắp mở phiên của chính nó.
            if cli_session_repo::has_active_run(conn, &t.id)? {
                return Ok(skipped("running"));
            }
            t.id
        }
        None => {
            let any: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM threads WHERE LOWER(COALESCE(workspace_id, '')) = LOWER(?1))", [&ws], |r| r.get(0),
            ).map_err(|e| AppError::Internal(format!("report session: {e}")))?;
            if any { return Ok(skipped("no_role_chat")); }
            thread_repo::create_thread(conn, &fresh)?;
            fresh.id
        }
    };
    crate::db::lifecycle_repo::freeze(conn, &req.cli, &req.native_id)?;
    // seq 0: hội thoại này chưa thấy tin nào của chat, lượt tới sẽ gửi kèm.
    store::bind(conn, &id, &req.cli, &req.native_id, 0, unix_now())?;
    Ok(json!({ "ok": true, "linked": true, "created": created, "thread_id": id }))
}
