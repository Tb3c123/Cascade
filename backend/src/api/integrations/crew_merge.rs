//! Nút "Gộp nhánh" của Bàn tròn: gộp nhánh của chat hoặc của một ghế sửa mã.
use crate::auth::middleware::AuthSession;
use crate::db::{cli_session_repo, crew_repo, thread_repo};
use crate::error::AppError;
use crate::state::AppState;
use crate::worktree::{ops, store};
use axum::extract::{Path, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Deserialize)]
pub struct MergeReq {
    pub branch: Option<String>,
}

pub async fn merge(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>,
    Json(req): Json<MergeReq>) -> Result<Json<Value>, AppError> {
    let (thread, own, seats) = st.db.run(move |c| {
        let thread = thread_repo::get_thread(c, &id)?
            .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        if cli_session_repo::has_active_run(c, &id)? {
            return Err(AppError::Conflict("Chat đang chạy, chờ xong lượt rồi hãy gộp.".into()));
        }
        let mut seats: Vec<String> = crew_repo::get_latest(c, &id)?.into_iter()
            .flat_map(|s| s.members).filter_map(|m| m.worktree_branch).filter(|b| !b.is_empty()).collect();
        seats.sort();
        seats.dedup();
        Ok((thread, store::get(c, &id)?, seats))
    }).await?;

    let branch = match (req.branch.filter(|b| !b.is_empty()), &own) {
        (Some(b), w) if seats.contains(&b) || w.as_ref().is_some_and(|w| w.branch == b) => b,
        (Some(b), _) => return Err(AppError::BadRequest(format!("Nhánh {b} không thuộc chat hay Bàn tròn này."))),
        (None, Some(w)) => w.branch.clone(),
        (None, None) if seats.len() == 1 => seats[0].clone(),
        (None, None) if seats.is_empty() => return Err(AppError::BadRequest("Không có nhánh nào để gộp.".into())),
        (None, None) => return Err(AppError::BadRequest(format!("Hãy chọn một nhánh: {}.", seats.join(", ")))),
    };
    let kb_task = thread.kanboard_task_id;
    let dir = own.as_ref().map(|w| w.path.clone()).or(thread.workspace_path)
        .ok_or_else(|| AppError::BadRequest("Chat không thuộc dự án nào.".into()))?;
    let name = branch.clone();
    let result = tokio::task::spawn_blocking(move || match own {
        Some(w) if w.branch == name => ops::merge(w.repo_path.as_ref(), w.path.as_ref(), &name, &w.base_ref),
        _ => {
            // Nhánh của ghế gộp vào nhánh đang mở của chat (worktree riêng nếu có, không thì dự án).
            let repo = PathBuf::from(dir);
            let base = ops::target_of(&repo, &name)?;
            match ops::worktree_of(&repo, &name) {
                Some(path) => ops::merge(&repo, &path, &name, &base),
                None => ops::merge_into(&repo, &name, &base),
            }
        }
    }).await.map_err(|e| AppError::Internal(format!("crew merge: {e}")))?;
    let out = report(&branch, result);
    if out.get("merged").and_then(Value::as_bool) == Some(true) {
        if let (Some(task_id), Some(msg)) = (kb_task, out.get("message").and_then(Value::as_str)) {
            spawn_kb_comment(st.config.clone(), task_id, format!("Bàn tròn gộp nhánh: {msg}"));
        }
    }
    Ok(Json(out))
}

pub(super) fn spawn_kb_comment(config: std::sync::Arc<crate::config::AppConfig>, task_id: i64, content: String) {
    tokio::spawn(async move {
        if crate::workspace::kanboard::KanboardConfig::load(&config).is_configured() {
            if let Err(err) = crate::workspace::kanboard::add_comment(&config, task_id, &content).await {
                tracing::warn!(task_id, "crew kanboard comment failed: {err}");
            }
        }
    });
}

fn report(branch: &str, result: Result<&'static str, String>) -> Value {
    match result {
        Ok("nothing") => json!({ "ok": true, "merged": false, "message": format!("Nhánh {branch} không có commit mới.") }),
        Ok(how) => json!({ "ok": true, "merged": true, "message": format!("Đã gộp {branch} ({how}).") }),
        Err(why) => {
            let files: Option<Vec<&str>> = why.strip_prefix("Xung đột ở: ")
                .and_then(|rest| rest.split(". Đã hủy").next()).map(|list| list.split(", ").collect());
            let mut out = json!({ "ok": false, "merged": false, "message": why });
            if let Some(files) = files {
                out["conflicts"] = json!(files);
            }
            out
        }
    }
}
