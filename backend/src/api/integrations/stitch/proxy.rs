//! Proxy ảnh Stitch: trình duyệt không có khóa API, nên máy chủ tải hộ và chỉ cho phép vài host của Google.
use super::load_stitch_key;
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

#[derive(Deserialize)]
pub struct AssetQuery { pub url: String }

/// Host của URL https hợp lệ nằm trong danh sách cho phép, không có user:pass hay cổng lạ.
pub fn allowed_host(url: &str) -> Option<&'static str> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    HOSTS.iter().copied().find(|h| *h == host)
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
        let _ = stdin.write_all(json!({ "url": q.url, "key": key, "max": MAX_BYTES }).to_string().as_bytes()).await;
    }
    let out = tokio::time::timeout(Duration::from_secs(15), child.wait_with_output()).await
        .map_err(|_| AppError::Internal("Stitch tải ảnh quá lâu".into()))?.map_err(|e| AppError::Internal(e.to_string()))?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| AppError::Internal(e.to_string()))?;
    let ct = v["ct"].as_str().unwrap_or("");
    let body = v["b64"].as_str().and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok());
    match body {
        Some(b) if ct.starts_with("image/") && b.len() <= MAX_BYTES => Ok((
            [(header::CONTENT_TYPE, ct.to_string()), (header::CACHE_CONTROL, "private, max-age=600".into()),
             (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into())], b).into_response()),
        _ => Err(AppError::Internal(format!("Stitch không trả ảnh ({})", v["err"].as_str().unwrap_or(ct)))),
    }
}

#[cfg(test)]
mod tests {
    use super::allowed_host;

    #[test]
    fn only_google_asset_hosts_over_https() {
        assert!(allowed_host("https://lh3.googleusercontent.com/aida/abc").is_some());
        assert!(allowed_host("https://stitch.googleapis.com/v1/x?y=1").is_some());
        assert!(allowed_host("http://lh3.googleusercontent.com/a").is_none());
        assert!(allowed_host("https://lh3.googleusercontent.com.evil.com/a").is_none());
        assert!(allowed_host("https://evil.com/?u=lh3.googleusercontent.com").is_none());
        assert!(allowed_host("https://stitch.googleapis.com@evil.com/a").is_none());
    }
}
