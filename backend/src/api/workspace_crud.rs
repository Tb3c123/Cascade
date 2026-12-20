//! Tạo và xoá Project (Workspace) đồng bộ 1:1 giữa Cascade với agy, claude, codex.

use crate::auth::middleware::AuthSession;
use crate::db::{cli_session_repo, thread_repo};
use crate::error::AppError;
use crate::runner::agy_project;
use crate::state::AppState;
use crate::storage::{delete::contained, native_cleanup};
use crate::workspace::discovery::{self, WorkspaceInfo};
use axum::extract::{Path as AxumPath, Query, State};
use axum::Json;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

#[derive(Deserialize)]
pub struct CreateWorkspaceReq {
    pub name: String,
}

#[derive(Deserialize)]
pub struct DeleteWorkspaceQuery {
    pub delete_files: Option<bool>,
    pub include_imported: Option<bool>,
}

fn sanitize_name(raw: &str) -> Result<(String, String), AppError> {
    let name = raw.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(AppError::BadRequest("Tên project phải từ 1 đến 64 ký tự.".into()));
    }
    if name.starts_with('.')
        || name.eq_ignore_ascii_case("shared")
        || name.contains("..")
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
    {
        return Err(AppError::BadRequest("Tên project chỉ được chứa chữ, số, khoảng trắng, '-', '_'.".into()));
    }
    let id = name.to_lowercase().replace(' ', "-");
    if id == "__root__" {
        return Err(AppError::BadRequest("Tên project không hợp lệ.".into()));
    }
    Ok((name.to_string(), id))
}

pub async fn create_workspace(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Json(req): Json<CreateWorkspaceReq>,
) -> Result<Json<WorkspaceInfo>, AppError> {
    let (name, id) = sanitize_name(&req.name)?;
    let dir = st.config.workspace_root.join(&name);
    if dir.exists() {
        return Err(AppError::Conflict(format!("Thư mục '{name}' đã tồn tại.")));
    }
    let existing = discovery::discover_projects(&st.config.workspace_root)?;
    if existing.iter().any(|p| p.id.eq_ignore_ascii_case(&id)) {
        return Err(AppError::Conflict(format!("Project id '{id}' đã tồn tại.")));
    }
    fs::create_dir_all(dir.join("memory"))
        .map_err(|e| AppError::Internal(format!("tạo thư mục project: {e}")))?;
    let yaml = format!("project:\n  id: {id}\n  name: \"{name}\"\n  constraints:\n    max_lines_per_file: 150\n");
    let agents = format!(
        "# {name}\n\n- Quy trình & chuẩn dùng chung: `../shared/templates/DEV_TEAM_RULES.md`\n\
         - Danh mục kỹ năng: `../shared/dev_skills/CATALOG.md`\n- Bộ nhớ dự án: `./memory/MEMORY.md`\n"
    );
    let ptr = "Tuân thủ đầy đủ quy định dự án tại `AGENTS.md`.\n";
    let mem = format!("# {name} — Memory\n");
    for (rel, body) in [
        ("project.yaml", yaml.as_str()),
        ("AGENTS.md", agents.as_str()),
        ("CLAUDE.md", ptr),
        ("GEMINI.md", ptr),
        ("memory/MEMORY.md", mem.as_str()),
    ] {
        fs::write(dir.join(rel), body).map_err(|e| AppError::Internal(format!("ghi {rel}: {e}")))?;
    }
    let _ = agy_project::resolve_or_create(&st.config, &dir, Some(&id));
    let info = discovery::discover_projects(&st.config.workspace_root)?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| AppError::Internal("Không đọc lại được project vừa tạo.".into()))?;
    Ok(Json(info))
}

fn cleanup_empty_claude_dir(claude_home: &Path, project_dir: &Path) {
    let encoded = project_dir.to_string_lossy().replace('/', "-");
    let dir = claude_home.join("projects").join(encoded);
    if !dir.is_dir() { return; }
    let has_jsonl = fs::read_dir(&dir).into_iter().flatten().flatten()
        .any(|e| e.path().extension().and_then(|x| x.to_str()) == Some("jsonl"));
    if !has_jsonl { let _ = fs::remove_dir_all(&dir); }
}

pub async fn delete_workspace(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    AxumPath(id): AxumPath<String>,
    Query(q): Query<DeleteWorkspaceQuery>,
) -> Result<Json<Value>, AppError> {
    if id == "__root__" {
        return Err(AppError::BadRequest("Không thể xoá workspace gốc.".into()));
    }
    let proj = discovery::discover_projects(&st.config.workspace_root)?
        .into_iter()
        .find(|p| p.id.eq_ignore_ascii_case(&id))
        .ok_or_else(|| AppError::NotFound(format!("Không tìm thấy project '{id}'.")))?;
    if proj.kind == "system" { return Err(AppError::BadRequest("Không xoá được dự án hệ thống (mã Cascade).".into())); }
    let pid = proj.id.clone();
    let worktrees = crate::worktree::api::list_for_workspace(&st, &proj.id).await;
    let (thread_count, sessions) = st.db.run(move |conn| {
        let mut stmt = conn.prepare("SELECT id FROM threads WHERE LOWER(workspace_id) = LOWER(?1)")
            .map_err(|e| AppError::Internal(format!("list project threads: {e}")))?;
        let tids: Vec<String> = stmt.query_map(params![pid], |r| r.get(0))
            .map_err(|e| AppError::Internal(format!("query project threads: {e}")))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError::Internal(format!("collect project threads: {e}")))?;
        for tid in &tids {
            if cli_session_repo::has_active_run(conn, tid)? {
                return Err(AppError::Conflict("Project còn hội thoại đang chạy, hãy Stop trước khi xoá.".into()));
            }
        }
        let mut all_sess = Vec::new();
        // Gom hết trước khi xoá: xoá thread trước sẽ gỡ liên kết, làm phiên bị đếm hai lần.
        for tid in &tids {
            all_sess.extend(crate::db::ledger_repo::owned_sessions(conn, tid)?);
        }
        for tid in &tids {
            thread_repo::delete_thread(conn, tid)?;
        }
        Ok((tids.len(), all_sess))
    }).await?;
    crate::worktree::api::remove_all(&st, worktrees).await;
    let report = native_cleanup::cleanup_thread_sessions(
        &st.db, &st.config, &sessions, q.include_imported.unwrap_or(false),
    ).await;
    let agy_removed = agy_project::remove_project(&st.config, &proj.dir);
    cleanup_empty_claude_dir(&st.config.claude_home, &proj.dir);
    let _ = fs::remove_dir_all(st.config.data_dir.join("workspaces").join(&proj.id));
    let mut files_deleted = false;
    if q.delete_files.unwrap_or(false) && contained(&st.config.workspace_root, &proj.dir) {
        files_deleted = fs::remove_dir_all(&proj.dir).is_ok();
    }
    Ok(Json(json!({
        "deleted": true, "threads_deleted": thread_count,
        "cleanup": report, "agy_project_removed": agy_removed, "files_deleted": files_deleted
    })))
}
