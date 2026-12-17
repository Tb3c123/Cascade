//! Project Overview API: git diff summary/stats, recursive file search & artifacts.
use crate::api::integrations::stitch::{load_stitch_link, resolve_ws_dir};
use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

#[derive(Deserialize)]
pub struct OverviewQuery { pub workspace_id: Option<String> }

#[derive(Deserialize)]
pub struct SearchFilesQuery { pub workspace_id: Option<String>, pub q: Option<String> }

pub async fn get_overview(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<OverviewQuery>,
) -> Result<Json<Value>, AppError> {
    let dir = resolve_ws_dir(&st.config, q.workspace_id.as_deref());
    let (changes, diff_text, added, deleted) = git_review(&dir);
    let artifacts = collect_artifacts(&st.config.data_dir, &dir, q.workspace_id.as_deref());
    let files = list_top_files(&dir);
    let stitch_link = load_stitch_link(&st.config, q.workspace_id.as_deref());
    Ok(Json(json!({
        "workspace_dir": dir,
        "git_changes": changes,
        "git_stats": { "added": added, "deleted": deleted },
        "git_diff": diff_text,
        "artifacts": artifacts,
        "files": files,
        "stitch_link": stitch_link,
    })))
}

pub async fn search_files(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<SearchFilesQuery>,
) -> Result<Json<Value>, AppError> {
    let dir = resolve_ws_dir(&st.config, q.workspace_id.as_deref());
    let needle = q.q.unwrap_or_default().trim().to_lowercase();
    let mut items = Vec::new();
    walk_files(&dir, "", 0, &needle, &mut items);
    Ok(Json(json!({ "items": items })))
}

fn walk_files(dir: &Path, prefix: &str, depth: usize, needle: &str, out: &mut Vec<Value>) {
    if depth > 4 || out.len() >= 25 { return; }
    let Ok(rd) = fs::read_dir(dir) else { return; };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        if out.len() >= 25 { break; }
        let name = e.file_name().to_string_lossy().to_string();
        if matches!(name.as_str(), ".git" | "node_modules" | "target" | ".state" | "__pycache__" | ".venv" | "dist") {
            continue;
        }
        let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        // Không đi theo symlink: tránh liệt kê tên tệp ngoài workspace.
        let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
        if needle.is_empty() || rel.to_lowercase().contains(needle) {
            out.push(json!({ "path": rel, "is_dir": is_dir }));
        }
        if is_dir && (!name.starts_with('.') || name == ".ai" || name == ".agents") {
            walk_files(&e.path(), &rel, depth + 1, needle, out);
        }
    }
}

fn git_review(dir: &Path) -> (Vec<Value>, String, usize, usize) {
    if !dir.join(".git").exists() { return (vec![], String::new(), 0, 0); }
    let status_out = Command::new("git").args(["status", "--short"]).current_dir(dir).output().ok();
    let changes: Vec<Value> = status_out.map(|o| {
        String::from_utf8_lossy(&o.stdout).lines().take(60).filter_map(|l| {
            let t = l.trim();
            if t.len() < 3 { return None; }
            Some(json!({ "status": l[..2].trim(), "path": l[3..].trim() }))
        }).collect()
    }).unwrap_or_default();
    let num_out = Command::new("git").args(["diff", "--numstat"]).current_dir(dir).output().ok();
    let (mut added, mut deleted) = (0usize, 0usize);
    if let Some(o) = num_out {
        for l in String::from_utf8_lossy(&o.stdout).lines() {
            let mut p = l.split_whitespace();
            added += p.next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
            deleted += p.next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
        }
    }
    let diff_out = Command::new("git").args(["diff", "--no-color"]).current_dir(dir).output().ok();
    let mut diff = diff_out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    if diff.len() > 24_000 {
        let mut end = 24_000;
        while !diff.is_char_boundary(end) { end -= 1; }
        diff.truncate(end);
        diff.push_str("\n... (truncated)");
    }
    (changes, diff, added, deleted)
}

fn collect_artifacts(data_dir: &Path, ws_dir: &Path, ws_id: Option<&str>) -> Vec<Value> {
    let mut items = Vec::new();
    for rel in ["DESIGN.md", "AGENTS.md", "memory/MEMORY.md", ".ai/PLAN.md", ".ai/REVIEW.md", ".ai/PLAN.html", ".ai/REPORT.html", ".state/runs/adhoc/checkpoint.md"] {
        if ws_dir.join(rel).is_file() {
            items.push(json!({ "name": rel, "path": rel, "kind": if rel == "DESIGN.md" { "design" } else { "doc" } }));
        }
    }
    if let Some(id) = ws_id.filter(|s| !s.is_empty()) {
        if data_dir.join("workspaces").join(id).join("context.md").is_file() {
            items.push(json!({ "name": "context.md (shared)", "path": "context.md", "kind": "context" }));
        }
    }
    for sub in [".stitch", "docs/design", ".ai/artifacts"] {
        if let Ok(rd) = fs::read_dir(ws_dir.join(sub)) {
            for e in rd.flatten().take(12) {
                if e.path().is_file() {
                    let rel = format!("{sub}/{}", e.file_name().to_string_lossy());
                    items.push(json!({ "name": rel, "path": rel, "kind": "design" }));
                }
            }
        }
    }
    items
}

fn list_top_files(dir: &Path) -> Vec<Value> {
    let Ok(rd) = fs::read_dir(dir) else { return vec![]; };
    let mut out: Vec<Value> = rd.flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "node_modules" || name == "target" { return None; }
        let is_dir = e.path().is_dir();
        Some(json!({ "name": name, "path": name, "is_dir": is_dir }))
    }).take(40).collect();
    out.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    out
}
