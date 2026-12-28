//! Fast 0-token disk discovery of CLI commands, workspace workflows and enabled custom skills.
pub mod builtins;
use super::discovery;
use builtins as slash_builtins;
use crate::config::AppConfig;
use serde::Serialize;
use std::collections::HashSet;
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize)]
pub struct SlashItem {
    pub name: String,
    pub kind: String,
    pub source: String,
    pub group: String,
    pub description: String,
    pub path: Option<String>,
}
fn item(name: &str, kind: &str, source: &str, group: &str, desc: String, path: Option<String>) -> SlashItem {
    SlashItem { name: name.to_string(), kind: kind.to_string(), source: source.to_string(), group: group.to_string(), description: desc, path }
}
pub fn discover_slash_items(config: &AppConfig, workspace_id: Option<&str>, cli_filter: Option<&str>) -> Vec<SlashItem> {
    let mut out = Vec::new();
    if let Some(ws) = resolve_ws_dir(config, workspace_id) {
        out.extend(scan_md_files(&ws.join(".claude/commands"), "ws", "command"));
        out.extend(scan_md_files(&ws.join(".agents/workflows"), "ws", "workflow"));
    }
    if cli_filter.is_none() || cli_filter == Some("claude") {
        let home = env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("/root"));
        out.extend(scan_md_files(&home.join(".claude/commands"), "claude", "command"));
    }
    out.extend(slash_builtins::builtin_commands(cli_filter));
    out.extend(crate::skills::slash_items(config, cli_filter));
    dedupe_and_sort(&mut out, cli_filter);
    out
}
pub fn extract_slash_skill_hints(prompt: &str, items: &[SlashItem]) -> Option<String> {
    let mut found: Vec<&SlashItem> = Vec::new();
    for tok in prompt.split_whitespace() {
        let Some(rest) = tok.strip_prefix('/') else { continue };
        let slug = rest.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '_');
        if slug.is_empty() {
            continue;
        }
        if let Some(it) = items.iter().find(|it| it.kind == "skill" && it.path.is_some() && it.name == slug) {
            if !found.iter().any(|f| f.name == it.name && f.source == it.source) {
                found.push(it);
            }
        }
    }
    if found.is_empty() {
        return None;
    }
    let mut out = String::from("[Slash Skills]\n");
    found.iter().for_each(|it| out.push_str(&format!("{} -> {}\n", it.name, it.path.as_deref().unwrap_or(""))));
    Some(out)
}
fn resolve_ws_dir(config: &AppConfig, workspace_id: Option<&str>) -> Option<PathBuf> {
    let id = workspace_id?.trim();
    if id.is_empty() || id == "sandbox" || id.contains('/') || id.contains('\\') || id.contains("..") {
        return None;
    }
    let root = fs::canonicalize(&config.workspace_root).ok()?;
    if id == "__root__" {
        return Some(root);
    }
    let projects = discovery::discover_projects(&config.workspace_root).ok()?;
    let proj = projects.into_iter().find(|p| p.id.eq_ignore_ascii_case(id))?;
    let canon = fs::canonicalize(&proj.dir).ok()?;
    if canon.starts_with(&root) { Some(canon) } else { None }
}
fn scan_md_files(dir: &Path, source: &str, kind: &str) -> Vec<SlashItem> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("md"))
        .filter_map(|p| {
            let name = p.file_stem()?.to_str()?.to_string();
            Some(item(&name, kind, source, source, parse_md_description(&p), Some(p.display().to_string())))
        })
        .collect()
}
fn parse_md_description(path: &Path) -> String {
    let Ok(file) = File::open(path) else { return String::new() };
    let lines: Vec<String> = BufReader::new(file).lines().take(15).map_while(Result::ok).collect();
    if lines.first().is_some_and(|l| l.trim() == "---") {
        for l in lines.iter().skip(1).take_while(|l| l.trim() != "---") {
            if let Some(rest) = l.trim().strip_prefix("description:") {
                return rest.trim().trim_matches('"').to_string();
            }
        }
    }
    lines.iter().find_map(|l| l.trim().strip_prefix("# ")).unwrap_or("").trim().to_string()
}
fn rank_item(it: &SlashItem, cli_filter: Option<&str>) -> u8 {
    let is_cmd = it.kind == "command" || it.group == "cli";
    let hit = Some(it.source.as_str()) == cli_filter;
    if it.group == "ws" { 0 } else if is_cmd && hit { 1 } else if is_cmd { 2 } else if hit { 3 } else if it.source == "shared" { 5 } else { 4 }
}
fn dedupe_and_sort(items: &mut Vec<SlashItem>, cli_filter: Option<&str>) {
    let mut seen = HashSet::new();
    items.retain(|it| seen.insert((it.name.clone(), it.source.clone())));
    items.sort_by(|a, b| rank_item(a, cli_filter).cmp(&rank_item(b, cli_filter)).then_with(|| a.name.cmp(&b.name)));
}
#[cfg(test)]
mod tests;
