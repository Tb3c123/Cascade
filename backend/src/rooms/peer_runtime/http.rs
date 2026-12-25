//! Gọi JSON tới Host qua `python3` + urllib. Token đi qua stdin, không theo chuyển hướng.
use crate::error::AppError;
use serde_json::{json, Value};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const PY: &str = r#"import json, sys, urllib.error, urllib.request
class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **k): return None
p = json.loads(sys.stdin.buffer.read())
h = {"Accept": "application/json", "User-Agent": "self-hosted-peer", "Authorization": "Bearer " + p["bearer"]}
data = None
if p["body"] is not None:
    data = json.dumps(p["body"]).encode()
    h["Content-Type"] = "application/json"
try:
    req = urllib.request.Request(p["url"], data=data, headers=h, method=p["method"])
    try:
        r = urllib.request.build_opener(NoRedirect).open(req, timeout=15)
    except urllib.error.HTTPError as e:
        r = e
    raw = r.read(4194304)
    try: body = json.loads(raw)
    except ValueError: body = None
    print(json.dumps({"status": r.getcode(), "body": body}))
except Exception as e:
    print(json.dumps({"err": type(e).__name__}))"#;

/// Chỉ `https://`; `http://` loopback chỉ khi bật `CASCADE_ALLOW_HTTP_PEER=1` để thử tại chỗ.
pub fn check_url(url: &str) -> Result<(), AppError> {
    if url.starts_with("https://") {
        return Ok(());
    }
    let authority = url.strip_prefix("http://").and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or("");
    let loopback = !authority.contains('@') && matches!(authority.split(':').next(), Some("127.0.0.1" | "localhost"));
    if loopback && std::env::var("CASCADE_ALLOW_HTTP_PEER").as_deref() == Ok("1") {
        return Ok(());
    }
    Err(AppError::BadRequest("Địa chỉ Host phải dùng https://.".into()))
}

/// Trả `(mã HTTP, thân JSON)`; `body = None` là GET.
pub async fn call(url: &str, bearer: &str, body: Option<Value>) -> Result<(u64, Value), AppError> {
    send(None, url, bearer, body).await
}

pub async fn patch(url: &str, bearer: &str, body: Value) -> Result<(u64, Value), AppError> {
    send(Some("PATCH"), url, bearer, Some(body)).await
}

async fn send(method: Option<&str>, url: &str, bearer: &str, body: Option<Value>) -> Result<(u64, Value), AppError> {
    check_url(url)?;
    let fail = |why: String| AppError::Internal(format!("Không gọi được Host: {why}"));
    let py = std::env::var("CASCADE_PYTHON").unwrap_or_else(|_| "python3".into());
    let mut child = Command::new(py).args(["-I", "-c", PY])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
        .kill_on_drop(true).spawn().map_err(|e| fail(e.to_string()))?;
    if let Some(mut stdin) = child.stdin.take() {
        let input = json!({ "method": method, "url": url, "bearer": bearer, "body": body }).to_string();
        stdin.write_all(input.as_bytes()).await.map_err(|e| fail(e.to_string()))?;
    }
    let out = tokio::time::timeout(Duration::from_secs(20), child.wait_with_output()).await
        .map_err(|_| fail("quá thời gian chờ".into()))?
        .map_err(|e| fail(e.to_string()))?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| fail("phản hồi không đọc được".into()))?;
    match v["status"].as_u64() {
        Some(status) => Ok((status, v["body"].clone())),
        None => Err(fail(v["err"].as_str().unwrap_or("không rõ lỗi").to_string())),
    }
}

/// Lỗi Host trả về, giữ nguyên thông báo tiếng Việt của Host.
pub fn host_error(status: u64, body: &Value) -> AppError {
    let msg = body["error"]["message"].as_str().map_or_else(|| format!("Host trả mã {status}."), str::to_string);
    match status {
        401 | 403 => AppError::Forbidden(msg),
        404 => AppError::NotFound(msg),
        409 => AppError::Conflict(msg),
        _ => AppError::Internal(msg),
    }
}
