//! Read-only workspace file preview & raw image access, confined to safe roots.
use crate::config::AppConfig;
use crate::error::AppError;
use crate::storage::linked_ws::LinkedWorkspace;
use crate::workspace::discovery;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::{env, fs};

const MAX_BYTES: u64 = 256 * 1024;
const MAX_LINES: usize = 1500;
const MAX_HTML_BYTES: u64 = 4 * 1024 * 1024;
const MAX_HTML_LINES: usize = 6000;
const MAX_IMAGE_BYTES: u64 = 10 * 1024 * 1024;
const SENSITIVE_EXT: &[&str] = &["sqlite", "db", "pem", "key"];

#[derive(Debug, Serialize)]
pub struct FilePreview {
    pub path: String, pub name: String, pub kind: String, pub lang: String, pub content: String,
    pub total_lines: usize, pub truncated: bool, pub age_secs: u64,
}

fn block_sensitive(raw: &str) -> Result<(), AppError> {
    let lower = raw.to_lowercase();
    let name = Path::new(&lower).file_name().and_then(|s| s.to_str()).unwrap_or("");
    if name == ".env" || name.ends_with(".env") || name == "master.key" || name == "credentials" {
        return Err(AppError::Forbidden("Tệp nhạy cảm bị chặn.".into()));
    }
    if let Some(ext) = Path::new(&lower).extension().and_then(|s| s.to_str()) {
        if SENSITIVE_EXT.contains(&ext) {
            return Err(AppError::Forbidden("Tệp nhạy cảm bị chặn.".into()));
        }
    }
    Ok(())
}

fn base_dir_for(config: &AppConfig, linked: &[LinkedWorkspace], workspace_id: Option<&str>) -> PathBuf {
    let ws = workspace_id.map(str::trim).filter(|s| !s.is_empty() && *s != "sandbox" && *s != "__root__");
    if let Some(id) = ws {
        if let Ok(projects) = discovery::discover_with_linked(&config.workspace_root, linked) {
            if let Some(p) = projects.into_iter().find(|p| p.id.eq_ignore_ascii_case(id)) {
                return p.dir;
            }
        }
    }
    config.workspace_root.clone()
}

pub fn resolve_safe_path(config: &AppConfig, raw_path: &str, workspace_id: Option<&str>) -> Result<PathBuf, AppError> {
    resolve_safe_path_with_linked(config, &[], raw_path, workspace_id)
}

pub fn resolve_safe_path_with_linked(
    config: &AppConfig,
    linked: &[LinkedWorkspace],
    raw_path: &str,
    workspace_id: Option<&str>,
) -> Result<PathBuf, AppError> {
    let mut p = raw_path.trim();
    if let Some(stripped) = p.strip_prefix("file://") {
        p = stripped;
    }
    if let Some(idx) = p.rfind("#L") {
        p = &p[..idx];
    }
    if p.is_empty() {
        return Err(AppError::BadRequest("Đường dẫn rỗng.".into()));
    }
    block_sensitive(p)?;
    let candidate = PathBuf::from(p);
    let full = if candidate.is_absolute() { candidate } else { base_dir_for(config, linked, workspace_id).join(candidate) };
    let canon = fs::canonicalize(&full).map_err(|_| AppError::NotFound("Không tìm thấy tệp.".into()))?;
    block_sensitive(&canon.to_string_lossy())?;

    let ws_root = fs::canonicalize(&config.workspace_root).unwrap_or_else(|_| config.workspace_root.clone());
    let home = env::var("HOME").or_else(|_| env::var("USERPROFILE")).unwrap_or_else(|_| "/root".into());
    let brain_dir = PathBuf::from(home).join(".gemini/antigravity-cli/brain");
    let brain = fs::canonicalize(&brain_dir).unwrap_or(brain_dir);
    let in_kit = fs::canonicalize(&config.shared_dir).is_ok_and(|kit| canon.starts_with(kit));
    let in_linked = linked.iter().any(|lw| fs::canonicalize(&lw.dir).is_ok_and(|d| canon.starts_with(d)));
    if canon.starts_with(&ws_root) || canon.starts_with(&brain) || in_kit || in_linked { Ok(canon) }
    else { Err(AppError::Forbidden("Đường dẫn ngoài phạm vi cho phép.".into())) }
}

fn is_image_ext(ext: &str) -> bool {
    matches!(ext, "png" | "jpg" | "jpeg" | "webp" | "svg" | "gif")
}

pub fn read_file_preview(config: &AppConfig, raw_path: &str, workspace_id: Option<&str>) -> Result<FilePreview, AppError> {
    read_file_preview_with_linked(config, &[], raw_path, workspace_id)
}

pub fn read_file_preview_with_linked(config: &AppConfig, linked: &[LinkedWorkspace], raw_path: &str, workspace_id: Option<&str>) -> Result<FilePreview, AppError> {
    let full = resolve_safe_path_with_linked(config, linked, raw_path, workspace_id)?;
    let meta = fs::metadata(&full).map_err(|e| AppError::Internal(format!("stat: {e}")))?;
    if !meta.is_file() {
        return Err(AppError::BadRequest("Không phải tệp.".into()));
    }
    let age_secs = meta.modified().ok().and_then(|t| t.elapsed().ok()).map_or(0, |d| d.as_secs());
    let name = full.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = full.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let path = full.to_string_lossy().to_string();
    if is_image_ext(&ext) {
        return Ok(FilePreview { path, name, kind: "image".into(), lang: ext, content: String::new(), total_lines: 0, truncated: false, age_secs });
    }
    let kind = match ext.as_str() { "md" | "markdown" => "markdown", "html" | "htm" => "html", _ => "code" };
    let (max_b, max_l) = if kind == "html" { (MAX_HTML_BYTES, MAX_HTML_LINES) } else { (MAX_BYTES, MAX_LINES) };
    let bytes = fs::read(&full).map_err(|e| AppError::Internal(format!("read: {e}")))?;
    let byte_truncated = bytes.len() as u64 > max_b;
    let capped = if byte_truncated { &bytes[..max_b as usize] } else { &bytes[..] };
    let text = String::from_utf8_lossy(capped).to_string();
    let all_lines: Vec<&str> = text.lines().collect();
    let total_lines = all_lines.len();
    let line_truncated = total_lines > max_l;
    let content = if line_truncated { all_lines[..max_l].join("\n") } else { all_lines.join("\n") };
    Ok(FilePreview { path, name, kind: kind.into(), lang: ext, content, total_lines, truncated: byte_truncated || line_truncated, age_secs })
}

pub fn read_raw_image(config: &AppConfig, raw_path: &str, workspace_id: Option<&str>) -> Result<(String, Vec<u8>), AppError> {
    read_raw_image_with_linked(config, &[], raw_path, workspace_id)
}

pub fn read_raw_image_with_linked(config: &AppConfig, linked: &[LinkedWorkspace], raw_path: &str, workspace_id: Option<&str>) -> Result<(String, Vec<u8>), AppError> {
    let full = resolve_safe_path_with_linked(config, linked, raw_path, workspace_id)?;
    let ext = full.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let content_type = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "gif" => "image/gif",
        _ => return Err(AppError::BadRequest("Định dạng ảnh không hỗ trợ.".into())),
    };
    let meta = fs::metadata(&full).map_err(|e| AppError::Internal(format!("stat: {e}")))?;
    if meta.len() > MAX_IMAGE_BYTES {
        return Err(AppError::PayloadTooLarge("Ảnh vượt quá 5 MB.".into()));
    }
    let bytes = fs::read(&full).map_err(|e| AppError::Internal(format!("read: {e}")))?;
    Ok((content_type.to_string(), bytes))
}

#[cfg(test)]
#[path = "file_reader_tests.rs"]
mod tests;
