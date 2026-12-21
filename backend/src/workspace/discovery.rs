//! Dynamic project discovery scanning <CASCADE_WORKSPACE_ROOT>/*/project.yaml.

use crate::error::AppError;
use crate::storage::linked_ws::LinkedWorkspace;
use serde::Serialize;
use serde_yaml::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Thư mục hệ thống trong Workspace: `app` (mã Cascade) và `kit` (nguồn kiến thức).
pub const SYSTEM_DIR: &str = "cascade";

#[derive(Clone, Debug, Serialize)]
pub struct WorkspaceInfo {
    pub id: String,
    pub name: String,
    pub dir: PathBuf,
    pub kind: String,
    pub has_agents_md: bool,
    pub kanboard_project_id: Option<i64>,
}

pub fn discover_projects(workspace_root: &Path) -> Result<Vec<WorkspaceInfo>, AppError> {
    discover_with_linked(workspace_root, &[])
}

pub fn discover_with_linked(
    workspace_root: &Path,
    linked: &[LinkedWorkspace],
) -> Result<Vec<WorkspaceInfo>, AppError> {
    let mut out = Vec::new();
    if workspace_root.is_dir() {
        out.push(WorkspaceInfo {
            id: "__root__".to_string(),
            name: "Toàn Workspace".to_string(),
            dir: workspace_root.to_path_buf(),
            kind: "root".to_string(),
            has_agents_md: workspace_root.join("AGENTS.md").is_file(),
            kanboard_project_id: None,
        });
    }
    let entries = match fs::read_dir(workspace_root) {
        Ok(e) => e,
        Err(_) => return Ok(out),
    };
    // Mã Cascade ở <root>/cascade/app là dự án hệ thống, không nằm ngang hàng các dự án khác.
    let app = workspace_root.join(SYSTEM_DIR).join("app");
    let mut seen: Vec<PathBuf> = Vec::new();
    if let Some(mut info) = parse_project_manifest("cascade", &app, &app.join("project.yaml")) {
        info.kind = "system".to_string();
        seen.extend(fs::canonicalize(&app));
        out.push(info);
    }
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let fname = entry.file_name().to_string_lossy().to_string();
        if fname.starts_with('.') || fname == "shared" || fname == SYSTEM_DIR {
            continue;
        }
        let manifest = path.join("project.yaml");
        // Liên kết cũ (vd Workspace/Cascade -> cascade/app) không được hiện thành dự án thứ hai.
        let real = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if !manifest.is_file() || seen.contains(&real) {
            continue;
        }
        if let Some(info) = parse_project_manifest(&fname, &path, &manifest) {
            seen.push(real);
            found.push(info);
        }
    }
    for lw in linked {
        if !lw.dir.is_dir() {
            continue;
        }
        let real = fs::canonicalize(&lw.dir).unwrap_or_else(|_| lw.dir.clone());
        if seen.contains(&real) {
            continue;
        }
        seen.push(real);
        let manifest = lw.dir.join("project.yaml");
        let kanboard_project_id = parse_project_manifest(&lw.id, &lw.dir, &manifest)
            .and_then(|i| i.kanboard_project_id);
        found.push(WorkspaceInfo {
            id: lw.id.clone(),
            name: lw.name.clone(),
            dir: lw.dir.clone(),
            kind: "linked".to_string(),
            has_agents_md: lw.dir.join("AGENTS.md").is_file(),
            kanboard_project_id,
        });
    }
    found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.extend(found);
    Ok(out)
}

fn parse_project_manifest(
    dir_name: &str,
    dir: &Path,
    manifest: &Path,
) -> Option<WorkspaceInfo> {
    let raw = fs::read_to_string(manifest).ok()?;
    let doc: Value = serde_yaml::from_str(&raw).ok()?;
    let proj = doc.get("project")?;
    let id = proj
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or(dir_name)
        .trim()
        .to_lowercase();
    let name = proj
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(dir_name)
        .trim()
        .to_string();
    let has_depts = doc.get("departments").and_then(Value::as_mapping).is_some();
    let kind = if has_depts {
        "homenas_ops".to_string()
    } else {
        "standalone_dev".to_string()
    };
    let kanboard_project_id = proj.get("kanboard_project_id").and_then(Value::as_i64);
    Some(WorkspaceInfo {
        id,
        name,
        dir: dir.to_path_buf(),
        kind,
        has_agents_md: dir.join("AGENTS.md").is_file(),
        kanboard_project_id,
    })
}
