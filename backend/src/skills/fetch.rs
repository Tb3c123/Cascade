//! Tải thử `SKILL.md` từ GitHub để xem trước; không lưu gì.

use super::{check::MAX_BYTES, valid_slug};
use crate::error::AppError;
use serde_json::{json, Value};
use std::{process::Stdio, time::Duration};
use tokio::{io::AsyncWriteExt, process::Command};

const HOSTS: [&str; 2] = ["github.com", "raw.githubusercontent.com"];
const PY: &str = include_str!("fetch_http.py");

fn bad(msg: &str) -> AppError { AppError::BadRequest(msg.to_string()) }

/// Chỉ nhận https tới đúng hai host (không user, không cổng); `/blob/` đổi sang raw.
pub fn normalize(url: &str) -> Result<String, AppError> {
    let deny = || bad("Chỉ nhận link https://github.com/... hoặc https://raw.githubusercontent.com/...");
    let url = url.trim();
    if url.len() > 2048 || url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') { return Err(deny()); }
    let rest = url.strip_prefix("https://").ok_or_else(deny)?;
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let (host, path) = rest.split_once('/').ok_or_else(deny)?;
    if !HOSTS.contains(&host) || path.is_empty() { return Err(deny()); }
    let parts: Vec<&str> = path.split('/').collect();
    if host == HOSTS[0] && parts.len() > 4 && parts[2] == "blob" {
        return Ok(format!("https://{}/{}/{}/{}", HOSTS[1], parts[0], parts[1], parts[3..].join("/")));
    }
    Ok(format!("https://{host}/{path}"))
}

fn slugify(s: &str) -> String {
    let mapped: String = s.to_ascii_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let joined = mapped.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    joined.chars().take(32).collect::<String>().trim_end_matches('-').to_string()
}

/// Ưu tiên `name` trong frontmatter, rồi tên thư mục chứa `SKILL.md` hoặc tên tệp.
pub fn suggested_slug(name: &str, url: &str) -> String {
    let mut parts = url.trim_end_matches('/').rsplit('/');
    let last = parts.next().unwrap_or("");
    let stem = last.split('.').next().unwrap_or("");
    let fallback = if stem.eq_ignore_ascii_case("skill") { parts.next().unwrap_or("") } else { stem };
    [name, fallback].into_iter().map(slugify).find(|s| valid_slug(s)).unwrap_or_default()
}

pub async fn fetch(url: &str) -> Result<String, AppError> {
    let target = normalize(url)?;
    let fail = |e: std::io::Error| AppError::Internal(format!("Không chạy được python3: {e}"));
    let mut child = Command::new("python3").args(["-c", PY]).stdin(Stdio::piped()).stdout(Stdio::piped())
        .stderr(Stdio::null()).kill_on_drop(true).spawn().map_err(fail)?;
    if let Some(mut stdin) = child.stdin.take() {
        let input = json!({ "url": target, "hosts": HOSTS, "max": MAX_BYTES }).to_string();
        stdin.write_all(input.as_bytes()).await.map_err(fail)?;
    }
    let out = tokio::time::timeout(Duration::from_secs(20), child.wait_with_output()).await
        .map_err(|_| bad("GitHub trả lời quá lâu."))?.map_err(fail)?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| AppError::Internal("Không đọc được kết quả tải.".into()))?;
    match v["text"].as_str() {
        Some(text) => Ok(text.to_string()),
        None => Err(AppError::BadRequest(format!("Không tải được: {}", v["error"].as_str().unwrap_or("lỗi không rõ")))),
    }
}
