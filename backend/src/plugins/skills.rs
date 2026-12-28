//! Skill của plugin trong danh sách hiệu lực (Hệ thống > Custom > Plugin) và kiểm trùng slug.

use super::{store, Manifest};
use crate::config::AppConfig;
use crate::skills::{check, Effective, Source};
use crate::workspace::{catalog, slash};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
pub struct Conflict { pub name: String, pub slug: String, pub reason: String, pub suggestion: String }

pub fn valid_slug(s: &str) -> bool {
    (1..=64).contains(&s.len()) && !s.starts_with('-') && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Slug đã có chủ và lý do; `skip` là plugin đang được cập nhật.
pub fn taken(cfg: &AppConfig, skip: Option<&str>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (id, p) in store::load(cfg).plugins.iter().filter(|(id, _)| skip != Some(id.as_str())) {
        for s in &p.manifest.skills { out.insert(s.slug.clone(), format!("skill của plugin {id}")); }
    }
    for slug in crate::skills::store::load(cfg).skills.into_keys() { out.insert(slug, "Custom Skill".into()); }
    for c in slash::builtins::builtin_commands(None) { out.insert(c.name, "lệnh có sẵn của CLI".into()); }
    for s in catalog::load_skill_catalog(cfg).unwrap_or_default() { out.insert(s.slug, "skill hệ thống".into()); }
    for r in crate::skills::RESERVED { out.insert(r.into(), "từ dành riêng".into()); }
    out
}

/// `<plugin>-<skill>`, thêm số khi vẫn trùng.
pub fn suggest(plugin_id: &str, slug: &str, used: impl Fn(&str) -> bool) -> String {
    let base: String = format!("{plugin_id}-{slug}").chars().take(60).collect();
    let base = base.trim_end_matches('-').to_string();
    std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}-{n}")))
        .find(|s| !used(s)).unwrap_or(base)
}

pub fn conflicts(cfg: &AppConfig, plugin_id: &str, m: &Manifest, skip: Option<&str>) -> Vec<Conflict> {
    let used = taken(cfg, skip);
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for s in &m.skills {
        let reason = used.get(&s.slug).cloned().or_else(|| seen.contains(&s.slug.as_str()).then(|| "skill khác trong plugin".into()));
        seen.push(&s.slug);
        let Some(reason) = reason else { continue };
        let suggestion = suggest(plugin_id, &s.slug, |x| used.contains_key(x) || m.skills.iter().any(|o| o.slug == x));
        out.push(Conflict { name: s.name.clone(), slug: s.slug.clone(), reason, suggestion });
    }
    out
}

/// Gồm cả plugin đang tắt; bỏ skill bị nguồn ưu tiên cao hơn che.
pub fn effective(cfg: &AppConfig) -> Vec<Effective> {
    let plugins = store::load(cfg).plugins;
    if plugins.is_empty() { return vec![]; }
    let mut used = taken_above(cfg);
    let mut out = Vec::new();
    for (id, p) in plugins {
        let hex = |s: &str| s.bytes().all(|b| b.is_ascii_hexdigit());
        if !valid_slug(&id) || p.sha.len() != 40 || !hex(&p.sha) { continue; }
        let root = store::version_dir(cfg, &id, &p.sha);
        for s in p.manifest.skills {
            if !valid_slug(&s.slug) || used.contains(&s.slug) { continue; }
            used.push(s.slug.clone());
            let dir = if s.dir.is_empty() { root.clone() } else { root.join(&s.dir) };
            out.push(Effective {
                source: Source::Plugin, plugin_id: Some(id.clone()), content: content(&root, &dir), dir,
                name: s.name, slug: s.slug, description: s.description, enabled: p.enabled, clis: p.clis.clone(),
            });
        }
    }
    out
}

fn taken_above(cfg: &AppConfig) -> Vec<String> {
    let mut out: Vec<String> = crate::skills::store::load(cfg).skills.into_keys().collect();
    out.extend(catalog::load_skill_catalog(cfg).unwrap_or_default().into_iter().map(|s| s.slug));
    out
}

/// Không đi theo symlink ra ngoài thư mục phiên bản, không đọc tệp quá lớn.
fn content(root: &std::path::Path, dir: &std::path::Path) -> Option<String> {
    let root = std::fs::canonicalize(root).ok()?;
    let file = std::fs::canonicalize(dir.join("SKILL.md")).ok()?;
    if !file.starts_with(&root) || std::fs::metadata(&file).ok()?.len() > check::MAX_BYTES as u64 { return None; }
    std::fs::read_to_string(file).ok()
}
