//! `active-skills/<cli>/`: `INDEX.md` và bản sao thư mục của các skill đang bật cho CLI đó.

use super::{effective_skills, mirror, store, CLIS};
use crate::config::AppConfig;
use crate::error::AppError;
use crate::runner::RunSpec;
use std::path::PathBuf;

pub fn dir(cfg: &AppConfig, cli: &str) -> PathBuf { cfg.data_dir.join("active-skills").join(cli) }
pub fn file(cfg: &AppConfig, cli: &str, slug: &str) -> PathBuf { dir(cfg, cli).join(slug).join("SKILL.md") }
pub fn index(cfg: &AppConfig, cli: &str) -> PathBuf { dir(cfg, cli).join("INDEX.md") }

pub fn has_enabled(cfg: &AppConfig, cli: &str) -> bool { effective_skills(cfg).iter().any(|s| s.on(cli)) }

/// Ghi đè tại chỗ rồi mới gỡ phần thừa, để lượt đang chạy không mất tệp của skill vẫn bật.
pub fn sync(cfg: &AppConfig) -> Result<(), AppError> {
    let io = |e: std::io::Error| AppError::Internal(format!("active-skills: {e}"));
    let skills = effective_skills(cfg);
    for cli in CLIS {
        let root = dir(cfg, cli);
        let mut kept: Vec<&String> = Vec::new();
        let mut list = String::from("# Skill tùy chỉnh đang bật\n\nChỉ mở `SKILL.md` khi việc cần tới.\n\n");
        for skill in skills.iter().filter(|s| s.on(cli)) {
            let Some(content) = skill.content.as_deref() else { continue };
            let path = file(cfg, cli, &skill.slug);
            mirror::copy(&skill.dir, &root.join(&skill.slug), content)?;
            let desc: String = skill.description.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
            let from = skill.plugin_id.as_ref().map(|id| format!(" (plugin:{id})")).unwrap_or_default();
            list.push_str(&format!("- `{}`{from} — {desc} → {}\n", skill.slug, path.display()));
            kept.push(&skill.slug);
        }
        if kept.is_empty() {
            if root.exists() { std::fs::remove_dir_all(&root).map_err(io)?; }
            continue;
        }
        store::write_private(&index(cfg, cli), &list)?;
        for e in std::fs::read_dir(&root).map_err(io)?.flatten() {
            let stale = e.path().is_dir() && !kept.iter().any(|s| e.file_name() == s.as_str());
            if stale { std::fs::remove_dir_all(e.path()).map_err(io)?; }
        }
    }
    Ok(())
}

/// Thư mục skill cấp cho lượt chạy. Lượt từ máy khác (đã `restrict`) không được gì.
pub fn run_dirs(cfg: &AppConfig, spec: &RunSpec) -> Vec<String> {
    let remote = spec.dispatch_depth >= 1 && spec.internal_token.is_empty() && !spec.attach_shared_dir;
    let root = dir(cfg, &spec.cli);
    if remote || !has_enabled(cfg, &spec.cli) || !root.is_dir() { return vec![]; }
    vec![root.to_string_lossy().into_owned()]
}
