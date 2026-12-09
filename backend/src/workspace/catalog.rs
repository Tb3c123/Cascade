//! Lazy-load skill catalog parser from shared CATALOG.md (max 2 skills/thread).

use crate::config::AppConfig;
use crate::error::AppError;
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

pub const MAX_SKILLS_PER_THREAD: usize = 2;

#[derive(Clone, Debug, Serialize)]
pub struct SkillEntry {
    pub slug: String,
    pub category: String,
    pub summary: String,
    pub path: String,
}

pub fn load_skill_catalog(config: &AppConfig) -> Result<Vec<SkillEntry>, AppError> {
    let primary = config.shared_dir.join("skills/dept-dev/CATALOG.md");
    let fallback = config.shared_dir.join("dev_skills/CATALOG.md");
    let target: PathBuf = if primary.is_file() {
        primary
    } else if fallback.is_file() {
        fallback
    } else {
        return Ok(Vec::new());
    };
    let text = fs::read_to_string(&target)
        .map_err(|e| AppError::Internal(format!("read CATALOG.md: {e}")))?;
    Ok(parse_catalog_markdown(&text))
}

pub fn parse_catalog_markdown(text: &str) -> Vec<SkillEntry> {
    let mut category = String::from("General");
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(heading) = trimmed.strip_prefix("## ") {
            category = heading.trim().to_string();
            continue;
        }
        if !trimmed.starts_with("| `") {
            continue;
        }
        let cols: Vec<&str> = trimmed.split('|').map(str::trim).collect();
        if cols.len() < 4 {
            continue;
        }
        let slug = cols[1].trim_matches('`').trim();
        let summary = cols[2];
        if !slug.is_empty() && !summary.is_empty() {
            out.push(SkillEntry {
                slug: slug.to_string(),
                category: category.clone(),
                summary: summary.to_string(),
                path: format!("skills/dept-dev/{slug}/SKILL.md"),
            });
        }
    }
    out
}

pub fn validate_skills(selected: &[String], catalog: &[SkillEntry]) -> Result<Vec<String>, AppError> {
    if selected.len() > MAX_SKILLS_PER_THREAD {
        return Err(AppError::BadRequest(format!(
            "Chỉ cho phép tối đa {MAX_SKILLS_PER_THREAD} skill mỗi Thread để chống tràn context."
        )));
    }
    let valid_set: HashSet<&str> = catalog.iter().map(|s| s.slug.as_str()).collect();
    let mut seen = HashSet::new();
    let mut clean = Vec::with_capacity(selected.len());
    for s in selected {
        let slug = s.trim();
        if slug.is_empty() {
            continue;
        }
        if !valid_set.is_empty() && !valid_set.contains(slug) {
            return Err(AppError::BadRequest(format!("Skill không tồn tại trong CATALOG: '{slug}'.")));
        }
        if seen.insert(slug.to_string()) {
            clean.push(slug.to_string());
        }
    }
    Ok(clean)
}
