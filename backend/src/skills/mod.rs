//! Skill tùy chỉnh: kho riêng trong `CASCADE_DATA_DIR`, bản đang bật cho từng CLI và `/slug`.

pub mod active;
pub mod check;
pub mod effective;
pub mod fetch;
pub mod live;
mod mirror;
pub mod record;
pub mod routes;
mod shell_reads;
pub mod store;

use crate::config::AppConfig;
use crate::error::AppError;
use crate::workspace::{catalog, slash};
pub use effective::{effective_skills, Effective, Source};

pub const CLIS: [&str; 3] = ["agy", "claude", "codex"];
/// Trùng tên route con của `/api/skills` nên không dùng làm slug được.
pub(crate) const RESERVED: [&str; 2] = ["fetch", "settings"];

/// `^[a-z0-9][a-z0-9-]{1,31}$`: chặn luôn `.`, `/` và `\`.
pub fn valid_slug(slug: &str) -> bool {
    (2..=32).contains(&slug.len())
        && !slug.starts_with('-')
        && slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn ensure_slug(slug: &str) -> Result<(), AppError> {
    if valid_slug(slug) { return Ok(()); }
    Err(AppError::BadRequest("Slug chỉ gồm a-z, 0-9, dấu '-', dài 2-32 ký tự và không bắt đầu bằng '-'.".into()))
}

/// Không cho đè skill hệ thống, lệnh có sẵn của CLI hay tên route.
pub fn ensure_free(cfg: &AppConfig, slug: &str) -> Result<(), AppError> {
    let taken = |what: &str| Err(AppError::Conflict(format!("'{slug}' trùng {what}, hãy chọn slug khác.")));
    if RESERVED.contains(&slug) { return taken("từ dành riêng"); }
    if slash::builtins::builtin_commands(None).iter().any(|c| c.name == slug) { return taken("lệnh có sẵn của CLI"); }
    if catalog::load_skill_catalog(cfg)?.iter().any(|s| s.slug == slug) { return taken("skill hệ thống"); }
    Ok(())
}

/// Đường dẫn `SKILL.md` đưa cho CLI, chung cho skill hệ thống lẫn skill do Cascade quản lý.
/// `None`: skill đang tắt hoặc không bật cho CLI này.
pub fn resolve(cfg: &AppConfig, skills: &[Effective], cli: &str, slug: &str) -> Option<String> {
    match skills.iter().find(|s| s.slug == slug) {
        None => Some(format!("dev_skills/{slug}/SKILL.md")),
        Some(s) if s.on(cli) => Some(active::file(cfg, cli, slug).display().to_string()),
        Some(_) => None,
    }
}

/// Các skill được gắn cho một thread: CATALOG.md cộng skill đang bật.
pub fn selectable(cfg: &AppConfig) -> Result<Vec<catalog::SkillEntry>, AppError> {
    let mut out = catalog::load_skill_catalog(cfg)?;
    out.extend(effective_skills(cfg).into_iter().filter(|s| s.enabled).map(|s| catalog::SkillEntry {
        path: format!("skills/{}/SKILL.md", s.slug), category: s.source.category().into(), summary: String::new(), slug: s.slug,
    }));
    Ok(out)
}

/// Mục `/slug` cho skill đang bật; không lọc CLI thì lấy đường dẫn của CLI đầu tiên được bật.
pub fn slash_items(cfg: &AppConfig, cli_filter: Option<&str>) -> Vec<slash::SlashItem> {
    let skills = effective_skills(cfg);
    let items = skills.iter().filter_map(|s| {
        let cli = match cli_filter { Some(c) => c, None => s.clis.first()?.as_str() };
        if !s.on(cli) || s.content.is_none() { return None; }
        Some(slash::SlashItem {
            name: s.slug.clone(), kind: "skill".into(), source: s.source.key().into(), group: s.source.key().into(),
            description: s.description.clone(), path: resolve(cfg, &skills, cli, &s.slug),
        })
    });
    items.collect()
}
