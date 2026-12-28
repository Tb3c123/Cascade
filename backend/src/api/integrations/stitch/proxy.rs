//! Proxy ảnh Stitch: trình duyệt không có khóa API, nên máy chủ tải hộ và chỉ cho phép vài host của Google.
use super::{call_stitch_raw, image::{image_from_json, image_of, safe_mime}, load_stitch_key};
use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::state::AppState;
use axum::{extract::{Query, State}, http::header, response::{IntoResponse, Response}};
use base64::Engine;
use serde::Deserialize;
use serde_json::json;
use std::{process::Stdio, time::Duration};
use tokio::{io::AsyncWriteExt, process::Command};

const KEY_HOST: &str = "stitch.googleapis.com";
const HOSTS: [&str; 2] = [KEY_HOST, "lh3.googleusercontent.com"];
const MAX_BYTES: usize = 8 * 1024 * 1024;
/// JSON chứa base64 lớn hơn ảnh gốc khoảng 33%.
const MAX_RAW_BYTES: usize = 11_500_000;

#[derive(Deserialize)]
pub struct AssetQuery { pub url: String }

/// Host của URL https hợp lệ nằm trong danh sách cho phép, không có user:pass hay cổng lạ.
pub fn allowed_host(url: &str) -> Option<&'static str> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    HOSTS.iter().copied().find(|h| *h == host)
}

#[derive(Deserialize)]
pub struct FileQuery { pub name: String }

/// `projects/<số>/files/<id>`: id chỉ gồm `[A-Za-z0-9_-]` nên không thể thoát đường dẫn.
pub fn valid_file_name(n: &str) -> bool {
    let p: Vec<&str> = n.split('/').collect();
    p.len() == 4 && p[0] == "projects" && p[2] == "files" && !p[1].is_empty() && p[1].bytes().all(|b| b.is_ascii_digit())
        && !p[3].is_empty() && p[3].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Giải mã base64 rồi chỉ nhận ảnh raster an toàn trong giới hạn dung lượng.
fn decode_image(mime: &str, b64: &str) -> Option<(&'static str, Vec<u8>)> {
    let mime = safe_mime(mime)?;
    let clean: String = b64.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = base64::engine::general_purpose::STANDARD.decode(clean).ok()?;
    (bytes.len() <= MAX_BYTES).then_some((mime, bytes))
}

/// Thân trả về của `asset`: hoặc JSON bọc ảnh base64, hoặc chính là ảnh.
fn asset_image(ct: &str, body: Vec<u8>) -> Option<(&'static str, Vec<u8>)> {
    if body.len() > MAX_RAW_BYTES { return None; }
    if ct.to_ascii_lowercase().contains("json") || body.trim_ascii_start().starts_with(b"{") {
        let (mime, b64) = image_from_json(&serde_json::from_slice(&body).ok()?)?;
        return decode_image(&mime, &b64);
    }
    let mime = safe_mime(ct)?;
    (body.len() <= MAX_BYTES).then_some((mime, body))
}

fn image_response(mime: &'static str, bytes: Vec<u8>) -> Response {
    ([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "private, max-age=600"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], bytes).into_response()
}

/// Ảnh của màn hình Stitch: tải qua công cụ `download_file` của MCP vì URL gốc đòi đăng nhập.
pub async fn file(State(st): State<AppState>, AuthSession(_): AuthSession, Query(q): Query<FileQuery>) -> Result<Response, AppError> {
    if !valid_file_name(&q.name) { return Err(AppError::BadRequest("Tên tệp Stitch không hợp lệ.".into())); }
    let key = load_stitch_key(&st.config);
    if key.is_empty() { return Err(AppError::BadRequest("Chưa cấu hình khóa Stitch.".into())); }
    let res = call_stitch_raw(&key, "download_file", json!({ "name": q.name })).await?;
    let (mime, b64) = image_of(&res).ok_or_else(|| AppError::Internal(format!("Stitch không trả ảnh: {}", res.to_string().chars().take(160).collect::<String>())))?;
    let (mime, bytes) = decode_image(&mime, &b64).ok_or_else(|| AppError::Internal("Tệp Stitch không phải ảnh hợp lệ.".into()))?;
    Ok(image_response(mime, bytes))
}

const PY: &str = r#"import base64, json, sys, urllib.request
class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **k): return None
p = json.loads(sys.stdin.read())
h = {"X-Goog-Api-Key": p["key"]} if p["key"] else {}
try:
    r = urllib.request.build_opener(NoRedirect).open(urllib.request.Request(p["url"], headers=h), timeout=12)
    body = r.read(p["max"] + 1)
    print(json.dumps({"ct": r.headers.get("Content-Type", ""), "b64": base64.b64encode(body).decode()}))
except Exception as e:
    print(json.dumps({"err": str(e)}))"#;

pub async fn asset(State(st): State<AppState>, AuthSession(_): AuthSession, Query(q): Query<AssetQuery>) -> Result<Response, AppError> {
    let host = allowed_host(&q.url).ok_or_else(|| AppError::BadRequest("URL không thuộc host Stitch được phép.".into()))?;
    // Khóa chỉ gửi cho chính Stitch, không bao giờ gửi sang host ảnh.
    let key = if host == KEY_HOST { load_stitch_key(&st.config) } else { String::new() };
    let mut child = Command::new("python3").args(["-c", PY]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().map_err(|e| AppError::Internal(e.to_string()))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(json!({ "url": q.url, "key": key, "max": MAX_RAW_BYTES }).to_string().as_bytes()).await;
    }
    let out = tokio::time::timeout(Duration::from_secs(15), child.wait_with_output()).await
        .map_err(|_| AppError::Internal("Stitch tải ảnh quá lâu".into()))?.map_err(|e| AppError::Internal(e.to_string()))?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| AppError::Internal(e.to_string()))?;
    let ct = v["ct"].as_str().unwrap_or("");
    let body = v["b64"].as_str().and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok());
    let (mime, bytes) = body.and_then(|b| asset_image(ct, b))
        .ok_or_else(|| AppError::Internal(format!("Stitch không trả ảnh ({})", v["err"].as_str().unwrap_or(ct))))?;
    Ok(image_response(mime, bytes))
}

#[cfg(test)]
#[path = "proxy_tests.rs"]
mod tests;
