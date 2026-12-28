//! Danh sách skill do Cascade quản lý, dùng chung cho sync, resolve, chọn skill và `/slug`.
//! Hiện chỉ có Custom Skill; Plugin Skill (Commit 2) nối thêm trong `effective_skills`, xếp sau Custom.

use super::{check, store, valid_slug};
use crate::config::AppConfig;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source { Custom }

impl Source {
    pub fn key(self) -> &'static str { "custom" }
    pub fn category(self) -> &'static str { "Tùy chỉnh" }
}

#[derive(Clone, Debug)]
pub struct Effective {
    pub source: Source,
    pub slug: String,
    #[allow(dead_code)] // Commit 2 dùng khi liệt kê Plugin Skill.
    pub name: String,
    pub description: String,
    /// Thư mục nguồn, chép nguyên sang `active-skills/`.
    pub dir: PathBuf,
    pub enabled: bool,
    pub clis: Vec<String>,
    /// Nội dung `SKILL.md` đã kiểm; `None` khi không đọc được (thiếu, symlink, quá lớn).
    pub content: Option<String>,
}

impl Effective {
    pub fn on(&self, cli: &str) -> bool { self.enabled && self.clis.iter().any(|c| c == cli) }
}

/// Gồm cả skill đang tắt, để `resolve` không nhầm chúng sang skill hệ thống cùng slug.
pub fn effective_skills(cfg: &AppConfig) -> Vec<Effective> {
    let custom = store::load(cfg).skills.into_iter().filter(|(slug, _)| valid_slug(slug));
    custom.map(|(slug, m)| {
        let content = store::read_content(cfg, &slug);
        let info = check::inspect(content.as_deref().unwrap_or_default());
        let name = if info.name.is_empty() { slug.clone() } else { info.name };
        Effective {
            source: Source::Custom, dir: store::skill_dir(cfg, &slug), name, description: info.description,
            enabled: m.enabled, clis: m.clis, content, slug,
        }
    }).collect()
}
