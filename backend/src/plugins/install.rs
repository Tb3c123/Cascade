//! Cài, cập nhật, bật/tắt và gỡ plugin; mọi thay đổi đi qua `store::modify`.

use super::{skills, staging, store, Manifest, McpPreview};
use crate::auth::unix_now;
use crate::config::AppConfig;
use crate::error::AppError;
use crate::skills::CLIS;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Default, Serialize)]
pub struct Diff { pub skills_added: Vec<String>, pub skills_removed: Vec<String>, pub skills_changed: Vec<String>, pub mcp_changed: Vec<String> }

fn missing(id: &str) -> AppError { AppError::NotFound(format!("Không có plugin '{id}'.")) }

pub fn clean_clis(clis: &[String]) -> Result<Vec<String>, AppError> {
    if let Some(x) = clis.iter().find(|c| !CLIS.contains(&c.as_str())) {
        return Err(AppError::BadRequest(format!("CLI không hợp lệ: {x}")));
    }
    Ok(CLIS.iter().filter(|c| clis.iter().any(|x| x == *c)).map(|c| c.to_string()).collect())
}

/// Chuyển `tree/` sang `plugins/<id>/<sha>/`; cùng SHA thì nội dung như nhau nên dùng lại.
fn place(cfg: &AppConfig, from: &Path, id: &str, sha: &str) -> Result<(), AppError> {
    let dest = store::version_dir(cfg, id, sha);
    if dest.is_dir() { return Ok(()); }
    fs::create_dir_all(store::plugin_dir(cfg, id))
        .and_then(|()| fs::rename(from.join("tree"), dest))
        .map_err(|e| AppError::Internal(format!("Không chuyển được plugin: {e}")))
}

pub fn install(cfg: &AppConfig, staging_id: &str, clis: Option<&[String]>, slugs: &HashMap<String, String>) -> Result<(), AppError> {
    let clis = clis.map(clean_clis).transpose()?.unwrap_or_else(|| CLIS.map(String::from).to_vec());
    let (dir, meta, mut m) = staging::open(cfg, staging_id)?;
    let id = meta.plugin_id.clone();
    for s in &mut m.skills {
        if let Some(x) = slugs.get(&s.name) { s.slug = x.clone(); }
        if !skills::valid_slug(&s.slug) {
            return Err(AppError::BadRequest(format!("Slug '{}' không hợp lệ (a-z, 0-9, '-', tối đa 64 ký tự).", s.slug)));
        }
    }
    store::modify(cfg, |st| {
        if st.plugins.contains_key(&id) {
            return Err(AppError::Conflict(format!("Plugin '{id}' đã cài. Hãy dùng Cập nhật hoặc gỡ trước.")));
        }
        if let Some(c) = skills::conflicts(cfg, &id, &m, None).first() {
            return Err(AppError::Conflict(format!("Slug '{}' trùng {}; gợi ý '{}'.", c.slug, c.reason, c.suggestion)));
        }
        place(cfg, &dir, &id, &meta.sha)?;
        st.plugins.insert(id.clone(), store::Plugin {
            url: meta.url.clone(), sha: meta.sha.clone(), enabled: true, clis, updated_at: unix_now(), manifest: m, mcp_states: Default::default(),
        });
        Ok(())
    })?;
    let _ = fs::remove_dir_all(dir);
    Ok(())
}

/// Giữ slug đã chốt cho skill cũ; skill mới bị trùng thì tự thêm tiền tố plugin.
pub fn keep_slugs(cfg: &AppConfig, id: &str, old: &Manifest, new: &mut Manifest) {
    let used = skills::taken(cfg, Some(id));
    let mut mine: Vec<String> = old.skills.iter().filter(|o| new.skills.iter().any(|n| n.name == o.name)).map(|o| o.slug.clone()).collect();
    for s in &mut new.skills {
        if let Some(o) = old.skills.iter().find(|o| o.name == s.name) { s.slug = o.slug.clone(); continue; }
        if used.contains_key(&s.slug) || mine.contains(&s.slug) {
            s.slug = skills::suggest(id, &s.slug, |x| used.contains_key(x) || mine.iter().any(|m| m == x));
        }
        mine.push(s.slug.clone());
    }
}

pub fn diff(old: &Manifest, new: &Manifest) -> Diff {
    let mut d = Diff::default();
    for s in &new.skills {
        match old.skills.iter().find(|o| o.name == s.name) {
            None => d.skills_added.push(s.name.clone()),
            Some(o) if o.digest != s.digest => d.skills_changed.push(s.name.clone()),
            _ => {}
        }
    }
    d.skills_removed = old.skills.iter().filter(|o| !new.skills.iter().any(|s| s.name == o.name)).map(|o| o.name.clone()).collect();
    let differs = |a: &[McpPreview], b: &[McpPreview]| a.iter().filter(|x| !b.contains(x)).map(|x| x.name.clone()).collect::<Vec<_>>();
    d.mcp_changed = differs(&new.mcp, &old.mcp);
    d.mcp_changed.extend(differs(&old.mcp, &new.mcp));
    d.mcp_changed.sort();
    d.mcp_changed.dedup();
    d
}

pub fn update(cfg: &AppConfig, id: &str, staging_id: &str) -> Result<(), AppError> {
    let (dir, meta, mut m) = staging::open(cfg, staging_id)?;
    store::modify(cfg, |st| {
        let p = st.plugins.get_mut(id).ok_or_else(|| missing(id))?;
        if meta.plugin_id != id || meta.url != p.url {
            return Err(AppError::BadRequest("Bản xem trước không thuộc plugin này.".into()));
        }
        keep_slugs(cfg, id, &p.manifest, &mut m);
        place(cfg, &dir, id, &meta.sha)?;
        (p.sha, p.manifest, p.updated_at) = (meta.sha.clone(), m, unix_now());
        super::mcp::revalidate(cfg, id, p);
        Ok(())
    })?;
    let _ = fs::remove_dir_all(dir);
    Ok(())
}

pub fn patch(cfg: &AppConfig, id: &str, enabled: Option<bool>, clis: Option<&[String]>) -> Result<(), AppError> {
    let clis = clis.map(clean_clis).transpose()?;
    store::modify(cfg, |st| {
        let p = st.plugins.get_mut(id).ok_or_else(|| missing(id))?;
        if let Some(on) = enabled { p.enabled = on; }
        if let Some(c) = clis { p.clis = c; }
        p.updated_at = unix_now();
        Ok(())
    })
}

pub fn remove(cfg: &AppConfig, id: &str) -> Result<(), AppError> {
    let gone = store::modify(cfg, |st| st.plugins.remove(id).ok_or_else(|| missing(id)))?;
    for m in &gone.manifest.mcp { crate::mcp::project::forget_server(cfg, &super::mcp::mcp_id(id, &m.name)); }
    // Đã dựng lại `active-skills/` nên không còn ai đọc thư mục này; sót lại thì dọn lúc khởi động.
    if let Err(e) = fs::remove_dir_all(store::plugin_dir(cfg, id)) { tracing::warn!("Không xóa được thư mục plugin {id}: {e}"); }
    Ok(())
}
