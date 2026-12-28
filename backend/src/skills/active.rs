//! `active-skills/<cli>/`: `INDEX.md` và bản sao `SKILL.md` của các skill đang bật cho CLI đó.

use super::{check, store, valid_slug, CLIS};
use crate::config::AppConfig;
use crate::error::AppError;
use crate::runner::RunSpec;
use std::path::PathBuf;

pub fn dir(cfg: &AppConfig, cli: &str) -> PathBuf { cfg.data_dir.join("active-skills").join(cli) }
pub fn file(cfg: &AppConfig, cli: &str, slug: &str) -> PathBuf { dir(cfg, cli).join(slug).join("SKILL.md") }
pub fn index(cfg: &AppConfig, cli: &str) -> PathBuf { dir(cfg, cli).join("INDEX.md") }

fn enabled<'a>(stored: &'a store::Stored, cli: &'a str) -> impl Iterator<Item = &'a String> {
    stored.skills.iter().filter(move |(slug, m)| valid_slug(slug) && m.on(cli)).map(|(slug, _)| slug)
}

pub fn has_enabled(stored: &store::Stored, cli: &str) -> bool { enabled(stored, cli).next().is_some() }

/// Ghi đè tại chỗ rồi mới gỡ phần thừa, để lượt đang chạy không mất tệp của skill vẫn bật.
pub fn sync(cfg: &AppConfig, stored: &store::Stored) -> Result<(), AppError> {
    let io = |e: std::io::Error| AppError::Internal(format!("active-skills: {e}"));
    for cli in CLIS {
        let root = dir(cfg, cli);
        let mut kept: Vec<&String> = Vec::new();
        let mut list = String::from("# Skill tùy chỉnh đang bật\n\nChỉ mở `SKILL.md` khi việc cần tới.\n\n");
        for slug in enabled(stored, cli) {
            let Some(content) = store::read_content(cfg, slug) else { continue };
            let path = file(cfg, cli, slug);
            store::write_private(&path, &content)?;
            let desc = check::inspect(&content).description;
            let desc: String = desc.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
            list.push_str(&format!("- `{slug}` — {desc} → {}\n", path.display()));
            kept.push(slug);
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
    if remote || !has_enabled(&store::load(cfg), &spec.cli) || !root.is_dir() { return vec![]; }
    vec![root.to_string_lossy().into_owned()]
}
