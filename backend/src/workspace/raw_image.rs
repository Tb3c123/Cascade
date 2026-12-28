//! Raw image access for `/api/files/raw`: stat first (ETag), read only when needed.
use crate::config::AppConfig;
use crate::error::AppError;
use crate::storage::linked_ws::LinkedWorkspace;
use crate::workspace::file_reader::resolve_safe_path_with_linked;
use std::fs;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

const MAX_IMAGE_BYTES: u64 = 10 * 1024 * 1024;
const MAX_HTML_BYTES: u64 = 4 * 1024 * 1024;
pub const HTML_TYPE: &str = "text/html; charset=utf-8";

pub struct RawImage {
    full: PathBuf,
    pub content_type: &'static str,
    pub etag: String,
}

impl RawImage {
    pub fn read(&self) -> Result<Vec<u8>, AppError> {
        fs::read(&self.full).map_err(|e| AppError::Internal(format!("read: {e}")))
    }
}

pub fn stat_raw_image(config: &AppConfig, linked: &[LinkedWorkspace], raw_path: &str, workspace_id: Option<&str>) -> Result<RawImage, AppError> {
    let full = resolve_safe_path_with_linked(config, linked, raw_path, workspace_id)?;
    let ext = full.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let content_type = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "gif" => "image/gif",
        "html" | "htm" => HTML_TYPE,
        _ => return Err(AppError::BadRequest("Định dạng ảnh không hỗ trợ.".into())),
    };
    let meta = fs::metadata(&full).map_err(|e| AppError::Internal(format!("stat: {e}")))?;
    let (limit, too_big) = if content_type == HTML_TYPE { (MAX_HTML_BYTES, "Tệp HTML vượt quá 4 MB.") } else { (MAX_IMAGE_BYTES, "Ảnh vượt quá 5 MB.") };
    if meta.len() > limit {
        return Err(AppError::PayloadTooLarge(too_big.into()));
    }
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    let etag = format!("\"{:x}-{mtime:x}\"", meta.len());
    Ok(RawImage { full, content_type, etag })
}

pub fn read_raw_image(config: &AppConfig, raw_path: &str, workspace_id: Option<&str>) -> Result<(String, Vec<u8>), AppError> {
    read_raw_image_with_linked(config, &[], raw_path, workspace_id)
}

pub fn read_raw_image_with_linked(config: &AppConfig, linked: &[LinkedWorkspace], raw_path: &str, workspace_id: Option<&str>) -> Result<(String, Vec<u8>), AppError> {
    let img = stat_raw_image(config, linked, raw_path, workspace_id)?;
    if img.content_type == HTML_TYPE {
        return Err(AppError::BadRequest("Định dạng ảnh không hỗ trợ.".into()));
    }
    Ok((img.content_type.to_string(), img.read()?))
}
