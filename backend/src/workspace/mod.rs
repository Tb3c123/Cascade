//! Workspace root discovery, path confinement, roles, skill catalog, and models.

pub mod catalog;
pub mod discovery;
pub mod file_reader;
pub mod kanboard;
pub mod kanboard_notify;
pub mod models;
pub mod native_sessions;
pub mod raw_image;
pub mod roles;
pub mod slash;

use crate::config::AppConfig;
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::linked_ws::{self, LinkedWorkspace};
use std::fs;
use std::path::PathBuf;

pub async fn all_projects(st: &AppState) -> Result<Vec<discovery::WorkspaceInfo>, AppError> {
    let linked = st.db.run(linked_ws::list).await?;
    discovery::discover_with_linked(&st.config.workspace_root, &linked)
}

pub fn resolve_workspace_cwd(
    config: &AppConfig,
    workspace_id: Option<&str>,
    thread_id: &str,
) -> Result<(Option<String>, PathBuf), AppError> {
    resolve_workspace_cwd_with_linked(config, &[], workspace_id, thread_id)
}

pub fn resolve_workspace_cwd_with_linked(
    config: &AppConfig,
    linked: &[LinkedWorkspace],
    workspace_id: Option<&str>,
    thread_id: &str,
) -> Result<(Option<String>, PathBuf), AppError> {
    let ws = workspace_id.map(str::trim).filter(|s| !s.is_empty());
    match ws {
        None | Some("sandbox") => {
            let safe_tid: String = thread_id
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            let dir = config.sandbox_dir(if safe_tid.is_empty() { "default" } else { &safe_tid });
            fs::create_dir_all(&dir)
                .map_err(|e| AppError::Internal(format!("create sandbox dir: {e}")))?;
            let canon = fs::canonicalize(&dir)
                .map_err(|e| AppError::Internal(format!("canon sandbox: {e}")))?;
            Ok((None, canon))
        }
        Some("__root__") => {
            let root = fs::canonicalize(&config.workspace_root)
                .map_err(|_| AppError::BadRequest("Thư mục Workspace gốc chưa tồn tại.".to_string()))?;
            Ok((Some("__root__".to_string()), root))
        }
        Some(id) => {
            if id.contains('/') || id.contains('\\') || id.contains("..") {
                return Err(AppError::Forbidden("ID workspace không hợp lệ.".to_string()));
            }
            let root = fs::canonicalize(&config.workspace_root)
                .map_err(|_| AppError::BadRequest("Không tìm thấy WORKSPACE_ROOT.".to_string()))?;
            let projects = discovery::discover_with_linked(&config.workspace_root, linked)?;
            let proj = projects
                .into_iter()
                .find(|p| p.id.eq_ignore_ascii_case(id))
                .ok_or_else(|| AppError::NotFound(format!("Không tìm thấy workspace '{id}'.")))?;
            let canon = fs::canonicalize(&proj.dir)
                .map_err(|e| AppError::Forbidden(format!("Đường dẫn workspace không hợp lệ: {e}")))?;
            if proj.kind != "linked" && !canon.starts_with(&root) {
                return Err(AppError::Forbidden("Chặn thoát phạm vi WORKSPACE_ROOT.".to_string()));
            }
            Ok((Some(proj.id), canon))
        }
    }
}
