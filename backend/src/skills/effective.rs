//! Danh sách skill do Cascade quản lý, dùng chung cho sync, resolve, chọn skill và `/slug`.
//! Custom Skill trước, Plugin Skill (`plugins::skills`) xếp sau và không che được Custom hay skill hệ thống.

use super::{check, store, valid_slug};
use crate::config::AppConfig;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source { Custom, Plugin }

impl Source {
    pub fn key(self) -> &'static str { if self == Self::Plugin { "plugin" } else { "custom" } }
    pub fn category(self) -> &'static str { if self == Self::Plugin { "Plugin" } else { "Tùy chỉnh" } }
}

#[derive(Clone, Debug)]
pub struct Effective {
    pub source: Source,
    pub plugin_id: Option<String>,
    pub slug: String,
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
    let mut out: Vec<Effective> = custom.map(|(slug, m)| {
        let content = store::read_content(cfg, &slug);
        let info = check::inspect(content.as_deref().unwrap_or_default());
        let name = if info.name.is_empty() { slug.clone() } else { info.name };
        Effective {
            source: Source::Custom, plugin_id: None, dir: store::skill_dir(cfg, &slug), name, description: info.description,
            enabled: m.enabled, clis: m.clis, content, slug,
        }
    }).collect();
    out.extend(crate::plugins::skills::effective(cfg));
    out
}
