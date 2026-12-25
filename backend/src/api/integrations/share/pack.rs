//! Đóng gói báo cáo HTML ngay trên máy chủ: đọc tệp nguồn và nhúng ảnh nội bộ thành data URL.
use crate::config::AppConfig;
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::linked_ws::LinkedWorkspace;
use crate::workspace::file_reader;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::collections::HashMap;
use std::ops::Range;

/// Trùng trần của `repo::create`: dừng sớm, không dựng chuỗi khổng lồ trong RAM.
const MAX_PACKED_BYTES: usize = 4 * 1024 * 1024;
const EXTERNAL: &[&str] = &["http:", "https:", "data:", "blob:", "mailto:", "javascript:", "#"];

pub async fn pack_from_disk(st: &AppState, source_path: &str, workspace_id: Option<&str>) -> Result<String, AppError> {
    if source_path.trim().is_empty() {
        return Err(AppError::BadRequest("Thiếu đường dẫn báo cáo.".into()));
    }
    let linked = st.db.run(crate::storage::linked_ws::list).await?;
    let config = st.config.clone();
    let source = source_path.to_string();
    let ws = workspace_id.map(str::to_string);
    tokio::task::spawn_blocking(move || pack(&config, &linked, &source, ws.as_deref()))
        .await
        .map_err(|e| AppError::Internal(format!("pack share join: {e}")))?
}

pub(crate) fn pack(config: &AppConfig, linked: &[LinkedWorkspace], source: &str, ws: Option<&str>) -> Result<String, AppError> {
    let preview = file_reader::read_file_preview_with_linked(config, linked, source, ws)?;
    if preview.kind != "html" {
        return Err(AppError::BadRequest("Chỉ chia sẻ được báo cáo HTML.".into()));
    }
    let html = preview.content;
    let mut cache: HashMap<&str, Option<String>> = HashMap::new();
    let mut out = String::with_capacity(html.len());
    let mut done = 0;
    for range in img_srcs(&html) {
        let raw = &html[range.clone()];
        let data = cache.entry(raw).or_insert_with(|| {
            let path = resolve_ref(source, raw)?;
            let (mime, bytes) = file_reader::read_raw_image_with_linked(config, linked, &path, ws).ok()?;
            Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
        });
        if let Some(url) = data {
            out.push_str(&html[done..range.start]);
            out.push_str(url);
            done = range.end;
        }
        if out.len() > MAX_PACKED_BYTES {
            return Err(AppError::PayloadTooLarge("Báo cáo chia sẻ vượt quá 4 MB.".into()));
        }
    }
    out.push_str(&html[done..]);
    Ok(out)
}

/// Vị trí giá trị (trong dấu nháy) của thuộc tính `src` ở mọi thẻ `<img>`.
fn img_srcs(html: &str) -> Vec<Range<usize>> {
    let lower = html.to_ascii_lowercase();
    let b = lower.as_bytes();
    let mut found = Vec::new();
    for (start, _) in lower.match_indices("<img") {
        let mut i = start + 4;
        if !b.get(i).is_some_and(|c| c.is_ascii_whitespace() || *c == b'/') {
            continue;
        }
        // Duyệt tới hết thẻ; bỏ qua trọn giá trị trong nháy để `>` bên trong không cắt thẻ.
        while i < b.len() && b[i] != b'>' {
            if b[i] != b'"' && b[i] != b'\'' {
                i += 1;
                continue;
            }
            let Some(len) = b[i + 1..].iter().position(|&c| c == b[i]) else { break };
            let head = lower[start..i].trim_end().strip_suffix('=').map(str::trim_end);
            let is_src = head.and_then(|h| h.strip_suffix("src"))
                .is_some_and(|h| h.ends_with(|c: char| c.is_ascii_whitespace() || matches!(c, '/' | '"' | '\'')));
            if is_src {
                found.push(i + 1..i + 1 + len);
            }
            i += len + 2;
        }
    }
    found
}

/// Giống `resolveReportRef` ở frontend: `None` với liên kết ngoài.
fn resolve_ref(report: &str, raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.is_empty() || EXTERNAL.iter().any(|p| lower.starts_with(p)) {
        return None;
    }
    let file_url = trimmed.strip_prefix("file://");
    let clean = file_url.unwrap_or(trimmed).split(['?', '#']).next().filter(|s| !s.is_empty())?;
    if file_url.is_some() || clean.starts_with('/') {
        return Some(clean.to_string());
    }
    let report = report.trim();
    let report = report.strip_prefix("file://").unwrap_or(report);
    let base = report.rsplit_once('/').map_or("", |(dir, _)| dir);
    let abs = report.starts_with('/');
    let mut stack: Vec<&str> = Vec::new();
    for seg in base.split('/').chain(clean.split('/')) {
        match seg {
            "" | "." => {}
            ".." if stack.last().is_some_and(|s| *s != "..") => { stack.pop(); }
            ".." if abs => {}
            s => stack.push(s),
        }
    }
    Some(format!("{}{}", if abs { "/" } else { "" }, stack.join("/")))
}
