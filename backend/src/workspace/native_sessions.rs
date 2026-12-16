//! Read-only discovery of existing native CLI sessions (agy, claude, codex).

use super::discovery::{self, WorkspaceInfo};
use crate::config::AppConfig;
use serde::Serialize;
use serde_json::Value;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};
use tokio::process::Command;

const MAX_PER_CLI: usize = 50;

#[derive(Clone, Debug, Serialize)]
pub struct NativeSessionItem {
    pub cli: String,
    pub native_id: String,
    pub title: String,
    pub modified_at: i64,
    pub status: String,
    pub workspace_id: Option<String>,
}

struct RawEntry { modified_at: i64, native_id: String, title: String, ctx: String, path: PathBuf }

pub async fn list_native_sessions(config: &AppConfig) -> Vec<NativeSessionItem> {
    let projects = discovery::discover_projects(&config.workspace_root).unwrap_or_default();
    let mut out = scan_agy(&config.agy_bin, &projects).await;
    out.extend(scan_jsonl_dir(&config.claude_home.join("projects"), "claude", 2, |ctx, _p| claude_workspace_id(ctx, &projects)));
    out.extend(scan_jsonl_dir(&config.codex_home.join("sessions"), "codex", 4, |_ctx, p| codex_workspace_id(p, &projects)));
    out
}

async fn scan_agy(agy_bin: &str, projects: &[WorkspaceInfo]) -> Vec<NativeSessionItem> {
    let fut = Command::new(agy_bin).args(["conversations", "list", "--limit", "0"]).output();
    let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(6), fut).await else {
        return vec![];
    };
    if !out.status.success() {
        return vec![];
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_agy_conversations(&text, projects)
}

pub fn parse_agy_conversations(stdout: &str, projects: &[WorkspaceInfo]) -> Vec<NativeSessionItem> {
    let mut items = Vec::new();
    for line in stdout.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 7 {
            continue;
        }
        let id = parts[0];
        if id.len() < 8 || !id.contains('-') {
            continue;
        }
        let status = parts[5].to_lowercase();
        let title = parts[6..].join(" ");
        let workspace_id = agy_workspace_id(&title, projects);
        items.push(NativeSessionItem {
            cli: "agy".to_string(), native_id: id.to_string(), title, modified_at: 0, status, workspace_id,
        });
        if items.len() >= MAX_PER_CLI {
            break;
        }
    }
    items
}

/// `[<Name>]` prefix of an agy title -> matching project id (by id, name, or dir name).
pub fn agy_workspace_id(title: &str, projects: &[WorkspaceInfo]) -> Option<String> {
    let rest = title.strip_prefix('[')?;
    let tag = rest[..rest.find(']')?].trim().to_lowercase();
    projects.iter().find(|p| p.id.to_lowercase() == tag || p.name.to_lowercase() == tag
        || p.dir.file_name().and_then(|f| f.to_str()).is_some_and(|f| f.to_lowercase() == tag)).map(|p| p.id.clone())
}

/// Claude stores sessions under `projects/<cwd-with-dashes>/*.jsonl`; match the trailing `-<dir_name>`.
pub fn claude_workspace_id(ctx: &str, projects: &[WorkspaceInfo]) -> Option<String> {
    let top = ctx.split('/').next().unwrap_or(ctx).to_lowercase();
    projects.iter().find(|p| p.dir.file_name().and_then(|f| f.to_str())
        .is_some_and(|f| top.ends_with(&format!("-{}", f.to_lowercase())))).map(|p| p.id.clone())
}

/// Codex session files start with a `session_meta` line carrying `cwd` (or `payload.cwd`).
pub fn codex_workspace_id(path: &Path, projects: &[WorkspaceInfo]) -> Option<String> {
    let mut line = String::new();
    BufReader::new(File::open(path).ok()?).read_line(&mut line).ok()?;
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    let cwd = v.pointer("/payload/cwd").or_else(|| v.get("cwd")).and_then(Value::as_str)?;
    projects.iter().find(|p| cwd.starts_with(p.dir.to_string_lossy().as_ref())).map(|p| p.id.clone())
}

/// codex nối phiên bằng UUID trong `session_meta`, không phải tên tệp rollout.
fn codex_session_id(path: &Path) -> Option<String> {
    let mut line = String::new();
    BufReader::new(File::open(path).ok()?).read_line(&mut line).ok()?;
    serde_json::from_str::<Value>(line.trim()).ok()?.pointer("/payload/id")?.as_str().map(str::to_string)
}

fn scan_jsonl_dir(
    root: &Path,
    cli: &str,
    max_depth: usize,
    infer_workspace: impl Fn(&str, &Path) -> Option<String>,
) -> Vec<NativeSessionItem> {
    let mut entries: Vec<RawEntry> = Vec::new();
    walk_jsonl(root, root, cli, 0, max_depth, &mut entries);
    entries.sort_by(|a, b| b.modified_at.cmp(&a.modified_at));
    entries.truncate(MAX_PER_CLI);
    entries.into_iter().map(|e| NativeSessionItem {
        cli: cli.to_string(), native_id: if cli == "codex" { codex_session_id(&e.path).unwrap_or(e.native_id) } else { e.native_id }, title: e.title, modified_at: e.modified_at,
        status: "saved".to_string(), workspace_id: infer_workspace(&e.ctx, &e.path),
    }).collect()
}

fn walk_jsonl(root: &Path, dir: &Path, cli: &str, depth: usize, max_depth: usize, acc: &mut Vec<RawEntry>) {
    if depth > max_depth {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() {
            walk_jsonl(root, &p, cli, depth + 1, max_depth, acc);
            continue;
        }
        if p.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let modified_at = ent.metadata().and_then(|m| m.modified()).ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
        let ctx = p.strip_prefix(root).ok().and_then(|r| r.parent())
            .map(|r| r.to_string_lossy().to_string()).unwrap_or_default();
        let title = if ctx.is_empty() { format!("{cli}: {stem}") } else { format!("{ctx} ({stem})") };
        acc.push(RawEntry { modified_at, native_id: stem.to_string(), title, ctx, path: p.clone() });
    }
}
