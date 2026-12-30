//! Tạo, liên kết thư mục và xoá Project (Workspace) đồng bộ 1:1 giữa Cascade với agy, claude, codex.

use crate::auth::{middleware::AuthSession, unix_now};
use crate::db::{cli_session_repo, thread_repo};
use crate::error::AppError;
use crate::runner::agy_project;
use crate::state::AppState;
use crate::storage::{delete::contained, linked_ws, native_cleanup, protect};
use crate::workspace::discovery::WorkspaceInfo;
use axum::extract::{Path as AxumPath, Query, State};
use axum::Json;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

#[derive(Deserialize)]
pub struct CreateWorkspaceReq {
    pub name: Option<String>,
    pub mode: Option<String>,
    pub path: Option<String>,
}

#[derive(Deserialize)]
pub struct DeleteWorkspaceQuery {
    pub delete_files: Option<bool>,
    pub include_imported: Option<bool>,
}

pub async fn create_workspace(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Json(req): Json<CreateWorkspaceReq>,
) -> Result<Json<WorkspaceInfo>, AppError> {
    let mode = req.mode.as_deref().unwrap_or("create").trim();
    let existing = crate::workspace::all_projects(&st).await?;
    let (id, dir) = if mode == "link" {
        let raw_path = req.path.as_deref().map(str::trim).filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::BadRequest("Cần nhập đường dẫn thư mục muốn liên kết.".into()))?;
        let canon = fs::canonicalize(raw_path)
            .map_err(|_| AppError::BadRequest("Thư mục không tồn tại hoặc không truy cập được.".into()))?;
        if !canon.is_dir() {
            return Err(AppError::BadRequest("Đường dẫn phải là một thư mục.".into()));
        }
        if existing.iter().any(|p| fs::canonicalize(&p.dir).ok().as_ref() == Some(&canon)) {
            return Err(AppError::Conflict("Thư mục này đã có trong danh sách project.".into()));
        }
        let fallback = canon.file_name().and_then(|s| s.to_str()).unwrap_or("project");
        let name = req.name.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(fallback).to_string();
        let mut id = linked_ws::slugify_id(&name);
        if existing.iter().any(|p| p.id.eq_ignore_ascii_case(&id)) {
            id = format!("{id}-{}", (unix_now() % 10000).abs());
        }
        let dir_str = canon.to_string_lossy().into_owned();
        let (id_db, name_db) = (id.clone(), name.clone());
        st.db.run(move |c| linked_ws::insert(c, &id_db, &name_db, &dir_str, unix_now())).await?;
        (id, canon)
    } else {
        let (name, id) = linked_ws::sanitize_name(req.name.as_deref().unwrap_or(""))?;
        let base = match req.path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(p) => fs::canonicalize(p).map_err(|_| AppError::BadRequest("Thư mục cha không tồn tại.".into()))?,
            None => st.config.workspace_root.clone(),
        };
        let dir: PathBuf = base.join(&name);
        if dir.exists() {
            return Err(AppError::Conflict(format!("Thư mục '{name}' đã tồn tại.")));
        }
        if existing.iter().any(|p| p.id.eq_ignore_ascii_case(&id)) {
            return Err(AppError::Conflict(format!("Project id '{id}' đã tồn tại.")));
        }
        linked_ws::scaffold_project_dir(&dir, &id, &name)?;
        if !contained(&st.config.workspace_root, &dir) {
            let dir_str = dir.to_string_lossy().into_owned();
            let (id_db, name_db) = (id.clone(), name.clone());
            st.db.run(move |c| linked_ws::insert(c, &id_db, &name_db, &dir_str, unix_now())).await?;
        }
        (id, dir)
    };
    let _ = agy_project::resolve_or_create(&st.config, &dir, Some(&id));
    let info = crate::workspace::all_projects(&st).await?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| AppError::Internal("Không đọc lại được project vừa tạo.".into()))?;
    Ok(Json(info))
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
    let proj = crate::workspace::all_projects(&st).await?
        .into_iter()
        .find(|p| p.id.eq_ignore_ascii_case(&id))
        .ok_or_else(|| AppError::NotFound(format!("Không tìm thấy project '{id}'.")))?;
    if proj.kind == "system" { return Err(AppError::BadRequest("Không xoá được dự án hệ thống (mã Cascade).".into())); }
    let pid = proj.id.clone();
    let is_linked = proj.kind == "linked";
    // Guard chạy trước mọi thao tác DB hay tệp.
    let (cfg, gid, gdir) = (st.config.clone(), proj.id.clone(), proj.dir.clone());
    st.db.run(move |conn| protect::check_workspace(conn, &cfg, &gid, Some(&gdir))).await?;
    let worktrees = crate::worktree::api::list_for_workspace(&st, &proj.id).await?;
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
        for tid in &tids {
            all_sess.extend(crate::db::ledger_repo::owned_sessions(conn, tid)?);
        }
        let tx = conn.unchecked_transaction().map_err(|e| AppError::Internal(format!("delete project: {e}")))?;
        for tid in &tids {
            thread_repo::delete_thread(conn, tid)?;
            crate::db::rooms::notifications::delete_for_thread(conn, tid)?;
        }
        if is_linked { let _ = linked_ws::delete(conn, &pid); }
        crate::db::rooms::local::forget_workspace(conn, &pid)?;
        tx.commit().map_err(|e| AppError::Internal(format!("delete project: {e}")))?;
        Ok((tids.len(), all_sess))
    }).await?;
    crate::worktree::api::remove_all(&st, worktrees).await;
    for forget in [crate::mcp::project::forget_workspace, crate::roles::forget_workspace] { forget(&st.config, &proj.id); }
    let report = native_cleanup::cleanup_thread_sessions(
        &st.db, &st.config, &sessions, q.include_imported.unwrap_or(false),
    ).await;
    let agy_removed = agy_project::remove_project(&st.config, &proj.dir);
    linked_ws::cleanup_empty_claude_dir(&st.config.claude_home, &proj.dir);
    let _ = fs::remove_dir_all(st.config.data_dir.join("workspaces").join(&proj.id));
    let mut files_deleted = false;
    if !is_linked && q.delete_files.unwrap_or(false) && contained(&st.config.workspace_root, &proj.dir) {
        files_deleted = fs::remove_dir_all(&proj.dir).is_ok();
    }
    Ok(Json(json!({
        "deleted": true, "threads_deleted": thread_count,
        "cleanup": report, "agy_project_removed": agy_removed, "files_deleted": files_deleted
    })))
}
