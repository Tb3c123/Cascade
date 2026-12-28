//! Skill tùy chỉnh: kho riêng trong `CASCADE_DATA_DIR`, bản đang bật cho từng CLI và `/slug`.

pub mod active;
pub mod check;
pub mod fetch;
pub mod routes;
pub mod store;

use crate::config::AppConfig;
use crate::error::AppError;
use crate::workspace::{catalog, slash};

pub const CLIS: [&str; 3] = ["agy", "claude", "codex"];
/// Trùng tên route con của `/api/skills` nên không dùng làm slug được.
const RESERVED: [&str; 2] = ["fetch", "settings"];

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

/// Đường dẫn `SKILL.md` đưa cho CLI, chung cho skill hệ thống lẫn tùy chỉnh.
/// `None`: skill tùy chỉnh đang tắt hoặc không bật cho CLI này.
pub fn resolve(cfg: &AppConfig, stored: &store::Stored, cli: &str, slug: &str) -> Option<String> {
    match stored.skills.get(slug) {
        None => Some(format!("dev_skills/{slug}/SKILL.md")),
        Some(m) if valid_slug(slug) && m.on(cli) => Some(active::file(cfg, cli, slug).display().to_string()),
        Some(_) => None,
    }
}

/// Các skill được gắn cho một thread: CATALOG.md cộng skill tùy chỉnh đang bật.
pub fn selectable(cfg: &AppConfig) -> Result<Vec<catalog::SkillEntry>, AppError> {
    let mut out = catalog::load_skill_catalog(cfg)?;
    for (slug, m) in store::load(cfg).skills {
        if !m.enabled || !valid_slug(&slug) { continue; }
        let path = format!("skills/{slug}/SKILL.md");
        out.push(catalog::SkillEntry { slug, category: "Tùy chỉnh".into(), summary: String::new(), path });
    }
    Ok(out)
}

/// Mục `/slug` cho skill đang bật; không lọc CLI thì lấy đường dẫn của CLI đầu tiên được bật.
pub fn slash_items(cfg: &AppConfig, cli_filter: Option<&str>) -> Vec<slash::SlashItem> {
    let stored = store::load(cfg);
    let items = stored.skills.iter().filter_map(|(slug, m)| {
        let cli = match cli_filter { Some(c) => c, None => m.clis.first()?.as_str() };
        if !valid_slug(slug) || !m.on(cli) { return None; }
        let info = check::inspect(&store::read_content(cfg, slug)?);
        Some(slash::SlashItem {
            name: slug.clone(), kind: "skill".into(), source: "custom".into(), group: "custom".into(),
            description: info.description, path: resolve(cfg, &stored, cli, slug),
        })
    });
    items.collect()
}
