//! Endpoints for HomeNas 1:1 workspace discovery, roles, skills, models, native sessions.

use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::state::AppState;
use crate::workspace::{catalog, models, native_sessions, roles, slash};
use axum::extract::{Path, Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Deserialize)]
pub struct SlashQuery {
    pub workspace_id: Option<String>,
    pub cli: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct FsDirsQuery { pub path: Option<String> }

#[derive(Debug, Deserialize)]
pub struct UpdateWorkspaceReq { pub name: Option<String>, pub path: String }

pub async fn browse_dirs(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<FsDirsQuery>,
) -> Result<Json<Value>, AppError> {
    Ok(Json(crate::storage::linked_ws::list_dirs(q.path.as_deref(), &st.config.workspace_root)?))
}

#[derive(Debug, Deserialize)]
pub struct CreateDirReq { pub parent: String, pub name: String }

pub async fn create_dir(
    AuthSession(_): AuthSession,
    Json(req): Json<CreateDirReq>,
) -> Result<Json<Value>, AppError> {
    let name = req.name.trim();
    if name.is_empty() || name.contains('/') || name.contains('\\') || name == "." || name == ".." {
        return Err(AppError::BadRequest("Tên thư mục không hợp lệ.".into()));
    }
    let parent = std::fs::canonicalize(req.parent.trim()).map_err(|_| AppError::BadRequest("Thư mục cha không tồn tại.".into()))?;
    let target = parent.join(name);
    if target.exists() { return Err(AppError::Conflict(format!("Thư mục '{name}' đã tồn tại."))); }
    std::fs::create_dir(&target).map_err(|e| AppError::Internal(format!("Không tạo được thư mục: {e}")))?;
    Ok(Json(json!({ "path": target.to_string_lossy() })))
}

pub async fn update_workspace(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
    Json(req): Json<UpdateWorkspaceReq>,
) -> Result<Json<crate::workspace::discovery::WorkspaceInfo>, AppError> {
    if id == "__root__" { return Err(AppError::BadRequest("Không thể đổi thư mục workspace gốc.".into())); }
    let proj = crate::workspace::all_projects(&st).await?.into_iter().find(|p| p.id.eq_ignore_ascii_case(&id))
        .ok_or_else(|| AppError::NotFound(format!("Không tìm thấy project '{id}'.")))?;
    if proj.kind == "system" { return Err(AppError::BadRequest("Không đổi được dự án hệ thống (mã Cascade).".into())); }
    let canon = std::fs::canonicalize(req.path.trim())
        .map_err(|_| AppError::BadRequest("Thư mục không tồn tại hoặc không truy cập được.".into()))?;
    if !canon.is_dir() { return Err(AppError::BadRequest("Đường dẫn phải là một thư mục.".into())); }
    let name = req.name.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&proj.name).to_string();
    let (pid, pid_thr, dir_str, dir_thr) = (proj.id.clone(), proj.id.clone(), canon.to_string_lossy().into_owned(), canon.to_string_lossy().into_owned());
    st.db.run(move |c| {
        crate::storage::linked_ws::upsert(c, &pid, &name, &dir_str, crate::auth::unix_now())?;
        c.execute("UPDATE threads SET workspace_path = ?1 WHERE LOWER(workspace_id) = LOWER(?2)", rusqlite::params![dir_thr, pid_thr])
            .map_err(|e| AppError::Internal(format!("update thread workspace_path: {e}")))?;
        Ok(())
    }).await?;
    let agy_id = crate::runner::agy_project::resolve_or_create(&st.config, &canon, Some(&proj.id));
    let info = crate::workspace::all_projects(&st).await?.into_iter().find(|p| p.id == proj.id)
        .ok_or_else(|| AppError::Internal("Không đọc lại được project sau khi cập nhật.".into()))?;
    let _ = agy_id;
    Ok(Json(info))
}

pub async fn list_workspaces(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<Value>, AppError> {
    let items = crate::workspace::all_projects(&st).await?;
    Ok(Json(json!({ "items": items })))
}

pub async fn list_workspace_roles(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let linked = st.db.run(crate::storage::linked_ws::list).await?;
    let items = roles::list_roles_with_linked(&st.config, &linked, Some(&id))?;
    Ok(Json(json!({ "items": items })))
}

pub async fn list_skills(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<Value>, AppError> {
    let items = catalog::load_skill_catalog(&st.config)?;
    Ok(Json(json!({ "items": items })))
}

pub async fn get_models(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<Value>, AppError> {
    let cat = models::get_models(&st.models, &st.config, false).await;
    Ok(Json(json!(cat)))
}

pub async fn refresh_models(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<Value>, AppError> {
    let cat = models::get_models(&st.models, &st.config, true).await;
    Ok(Json(json!(cat)))
}

pub async fn list_slash_items(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<SlashQuery>,
) -> Result<Json<Value>, AppError> {
    let items = slash::discover_slash_items(&st.config, q.workspace_id.as_deref(), q.cli.as_deref());
    Ok(Json(json!({ "items": items })))
}

pub async fn list_native_sessions(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
) -> Result<Json<Value>, AppError> {
    let items = native_sessions::list_native_sessions(&st.config).await;
    Ok(Json(json!({ "items": items })))
}
