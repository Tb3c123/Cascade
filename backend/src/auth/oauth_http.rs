//! Gọi GitHub/Google qua `python3` + urllib như các tích hợp khác, không thêm crate HTTP.
//! Mọi bí mật đi qua stdin để không lộ trong danh sách tiến trình.

use crate::error::AppError;
use serde_json::{json, Value};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const PY: &str = r#"import json, sys, urllib.error, urllib.parse, urllib.request
class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **k): return None
p = json.loads(sys.stdin.read())
h = {"Accept": "application/json", "User-Agent": "self-hosted-login"}
if p["bearer"]: h["Authorization"] = "Bearer " + p["bearer"]
data = urllib.parse.urlencode(p["form"]).encode() if p["form"] else None
try:
    req = urllib.request.Request(p["url"], data=data, headers=h)
    try:
        r = urllib.request.build_opener(NoRedirect).open(req, timeout=12)
    except urllib.error.HTTPError as e:
        r = e
    print(json.dumps({"status": r.getcode(), "body": json.loads(r.read(262144))}))
except Exception as e:
    print(json.dumps({"err": type(e).__name__}))"#;

pub struct HttpReply {
    pub status: u64,
    pub body: Value,
}

async fn call(url: &str, form: Value, bearer: &str) -> Result<HttpReply, AppError> {
    let fail = |why: String| AppError::Internal(format!("Không gọi được dịch vụ đăng nhập: {why}"));
    let py = std::env::var("CASCADE_PYTHON").unwrap_or_else(|_| "python3".into());
    let mut child = Command::new(py)
        .args(["-c", PY])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| fail(e.to_string()))?;
    if let Some(mut stdin) = child.stdin.take() {
        let input = json!({ "url": url, "form": form, "bearer": bearer }).to_string();
        stdin.write_all(input.as_bytes()).await.map_err(|e| fail(e.to_string()))?;
    }
    let out = tokio::time::timeout(Duration::from_secs(15), child.wait_with_output())
        .await
        .map_err(|_| fail("quá thời gian chờ".into()))?
        .map_err(|e| fail(e.to_string()))?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| fail("phản hồi không đọc được".into()))?;
    match v["status"].as_u64() {
        Some(status) => Ok(HttpReply { status, body: v["body"].clone() }),
        None => Err(fail(v["err"].as_str().unwrap_or("không rõ lỗi").to_string())),
    }
}

pub async fn post_form(url: &str, form: Value) -> Result<HttpReply, AppError> {
    call(url, form, "").await
}

pub async fn get_json(url: &str, bearer: &str) -> Result<HttpReply, AppError> {
    call(url, Value::Null, bearer).await
}

/// Mã hóa một giá trị trong query string (RFC 3986).
pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[test]
fn url_encode_escapes_reserved() {
    assert_eq!(url_encode("https://a.b/c?d=é"), "https%3A%2F%2Fa.b%2Fc%3Fd%3D%C3%A9");
}
