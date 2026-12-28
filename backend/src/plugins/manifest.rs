//! Đọc cấu trúc plugin đặt ở gốc repo: skill, MCP (xem trước) và các phần Cascade bỏ qua.

use super::{manifest_mcp, repo_url::slugify, tree::Tree, FileRec, Manifest, PluginSkill};
use crate::error::AppError;
use crate::skills::check;
use sha2::{Digest, Sha256};
use std::path::Path;

const IGNORED_DIRS: [&str; 5] = ["hooks", "rules", "commands", "agents", "bin"];

pub(super) fn has(tree: &Tree, path: &str) -> bool { tree.files.iter().any(|f| f.path == path) }

/// Chỉ đọc tệp có trong `ls-tree`, nên không thể đi ra ngoài repo.
pub(super) fn read(root: &Path, tree: &Tree, path: &str) -> Option<String> {
    let f = tree.files.iter().find(|f| f.path == path)?;
    let meta = std::fs::symlink_metadata(root.join(&f.path)).ok()?;
    if !meta.is_file() || meta.len() > check::MAX_BYTES as u64 { return None; }
    std::fs::read_to_string(root.join(&f.path)).ok()
}

fn digest<'a>(files: impl Iterator<Item = &'a FileRec>) -> String {
    let mut h = Sha256::new();
    for f in files { h.update(format!("{}\0{}\0{}\n", f.path, f.oid, f.exec)); }
    hex::encode(h.finalize())
}

/// `""` cho SKILL.md ở gốc, `skills/<x>` cho skill con.
fn skill_dir_of(path: &str) -> Option<&str> {
    if path == "SKILL.md" { return Some(""); }
    let dir = path.strip_suffix("/SKILL.md")?;
    dir.strip_prefix("skills/").filter(|n| !n.contains('/')).map(|_| dir)
}

fn skills(root: &Path, tree: &Tree, plugin_id: &str, ignored: &mut Vec<String>) -> Vec<PluginSkill> {
    let mut out: Vec<PluginSkill> = Vec::new();
    for f in &tree.files {
        let Some(dir) = skill_dir_of(&f.path) else { continue };
        let Some(content) = read(root, tree, &f.path) else {
            ignored.push(format!("{} (quá lớn hoặc không phải văn bản)", f.path));
            continue;
        };
        let info = check::inspect(&content);
        let mut name = dir.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or(plugin_id).to_string();
        while out.iter().any(|s| s.name == name) { name.push_str("-2"); }
        let slug = [info.name.as_str(), &name, plugin_id].iter().map(|s| slugify(s, 64)).find(|s| !s.is_empty()).unwrap_or_default();
        let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
        out.push(PluginSkill {
            name, slug, dir: dir.to_string(), description: info.description,
            digest: digest(tree.files.iter().filter(|x| x.path.starts_with(&prefix))),
        });
    }
    out
}

fn skipped(tree: &Tree, ignored: &mut Vec<String>) {
    let all = || tree.files.iter().map(|f| f.path.as_str()).chain(tree.symlinks.iter().map(String::as_str));
    for d in IGNORED_DIRS {
        if all().any(|p| p == d || p.strip_prefix(d).is_some_and(|r| r.starts_with('/'))) { ignored.push(format!("{d}/")); }
    }
    if all().any(|p| p == ".lsp.json") { ignored.push(".lsp.json".into()); }
    for link in &tree.symlinks {
        let skill = link == "skills" || link == "SKILL.md" || skill_dir_of(link).is_some()
            || link.strip_prefix("skills/").is_some_and(|r| !r.contains('/'));
        if skill || manifest_mcp::FILES.contains(&link.as_str()) { ignored.push(format!("{link} (symlink, không dùng được)")); }
    }
    if !tree.symlinks.is_empty() { ignored.push(format!("{} symlink bị bỏ qua", tree.symlinks.len())); }
}

fn marketplace(tree: &Tree) -> bool {
    has(tree, ".claude-plugin/marketplace.json")
        || tree.files.iter().any(|f| f.path.starts_with("plugins/") && f.path.ends_with("/plugin.json"))
}

pub fn parse(root: &Path, tree: &Tree, plugin_id: &str, repo: &str) -> Result<Manifest, AppError> {
    let mut ignored = Vec::new();
    let meta = manifest_mcp::plugin_json(root, tree);
    let found = skills(root, tree, plugin_id, &mut ignored);
    let mcp = manifest_mcp::collect(root, tree, meta.as_ref(), &mut ignored);
    if found.is_empty() && mcp.is_empty() {
        let msg = if marketplace(tree) {
            "Chỉ hỗ trợ plugin đặt ở gốc repo; chưa hỗ trợ repo marketplace nhiều plugin con."
        } else {
            "Không tìm thấy SKILL.md (gốc hoặc skills/*/) hay MCP dùng được ở gốc repo."
        };
        return Err(AppError::BadRequest(msg.into()));
    }
    skipped(tree, &mut ignored);
    if meta.as_ref().is_some_and(|m| m.get("hooks").is_some()) && !ignored.iter().any(|i| i == "hooks/") {
        ignored.push("hooks (khai trong plugin.json)".into());
    }
    let text = |k: &str| meta.as_ref().and_then(|m| m.get(k)).and_then(|v| v.as_str()).map(|s| s.trim().chars().take(200).collect::<String>());
    Ok(Manifest {
        name: text("name").filter(|s| !s.is_empty()).unwrap_or_else(|| repo.to_string()),
        description: text("description").unwrap_or_default(),
        partial: !ignored.is_empty(), symlinks_skipped: tree.symlinks.len(),
        skills: found, mcp, ignored,
    })
}
