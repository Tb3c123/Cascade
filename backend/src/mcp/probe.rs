//! Nút Kiểm tra: khởi động server, gọi `initialize` rồi `tools/list`, báo số tool hoặc lỗi.

use super::attach::{header, secret_env};
use super::probe_cache::{self, ProbeBadge};
use super::{entry_of, load, presets, resolve, Active};
use crate::config::AppConfig;
use crate::error::AppError;
use crate::quota::reap;
use serde::Serialize;
use serde_json::{json, Value};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

/// npx có thể phải tải gói ở lần đầu.
const TIMEOUT: Duration = Duration::from_secs(90);
const HTTP_PY: &str = include_str!("probe_http.py");
/// Biến của máy chủ mà server stdio được thừa hưởng; còn lại (token, khóa...) không lọt sang.
const ENV_KEEP: &[&str] = &["PATH", "HOME", "TMPDIR", "LANG", "LC_ALL", "NODE_ENV", "npm_config_cache",
    #[cfg(windows)] "SystemRoot", #[cfg(windows)] "PATHEXT", #[cfg(windows)] "USERPROFILE", #[cfg(windows)] "TEMP",
    #[cfg(windows)] "APPDATA", #[cfg(windows)] "LOCALAPPDATA"];

/// Lượt kiểm tra bị hủy giữa chừng vẫn dừng cả nhóm tiến trình (npx đẻ tiến trình cháu).
struct Group(Option<u32>);

impl Drop for Group {
    fn drop(&mut self) {
        #[cfg(unix)]
        // SAFETY: chỉ còn pid khi tiến trình con chưa được reap, nên pgid chưa bị dùng lại.
        if let Some(pid) = self.0 { unsafe { libc::kill(-(pid as libc::pid_t), libc::SIGKILL) }; }
    }
}

#[derive(Serialize)]
pub struct ProbeResult {
    pub ok: bool,
    pub tools: Vec<String>,
    pub error: Option<String>,
    /// Bằng 0 khi chưa chạy được gì (thiếu khóa, thiếu tệp...).
    pub duration_ms: u64,
    pub tested_at: u64,
    pub slow_codex: bool,
}

fn fail(msg: impl Into<String>) -> ProbeResult {
    ProbeResult { ok: false, tools: vec![], error: Some(msg.into()), duration_ms: 0, tested_at: 0, slow_codex: false }
}

fn tools_of(v: &Value) -> Vec<String> {
    v["result"]["tools"].as_array().map(|t| t.iter().filter_map(|x| x["name"].as_str().map(String::from)).collect()).unwrap_or_default()
}

async fn stdio(a: &Active) -> Result<Vec<String>, String> {
    let mut cmd = Command::new(&a.command);
    let kept = ENV_KEEP.iter().filter_map(|k| Some((*k, std::env::var_os(k)?)));
    cmd.args(&a.args).env_clear().envs(kept).envs(a.env.iter().cloned()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    if let (Some(name), Some(key)) = (secret_env(a), a.secret.as_ref()) { cmd.env(name, key); }
    reap::own_group(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("Không chạy được {}: {e}", a.command))?;
    let mut group = Group(child.id());
    let mut stdin = child.stdin.take().ok_or("không mở được stdin")?;
    let mut lines = BufReader::new(child.stdout.take().ok_or("không mở được stdout")?).lines();
    let mut stderr = child.stderr.take();
    let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"cascade","version":"1"}}});
    let talk = async {
        stdin.write_all(format!("{init}\n").as_bytes()).await.map_err(|e| e.to_string())?;
        let mut sent_list = false;
        while let Ok(Some(line)) = lines.next_line().await {
            let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
            if msg["id"] == 1 && !sent_list {
                let next = "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\",\"params\":{}}\n";
                stdin.write_all(next.as_bytes()).await.map_err(|e| e.to_string())?;
                sent_list = true;
            } else if msg["id"] == 2 {
                return msg.get("error").map_or_else(|| Ok(tools_of(&msg)), |e| Err(e["message"].as_str().unwrap_or("lỗi").to_string()));
            }
        }
        Err("server thoát trước khi trả danh sách tool".to_string())
    };
    let res = tokio::time::timeout(TIMEOUT, talk).await.unwrap_or_else(|_| Err("quá 90 giây không trả lời".into()));
    reap::kill_and_reap(&mut child).await;
    group.0 = None;
    if res.is_err() {
        let mut buf = String::new();
        if let Some(e) = stderr.as_mut() {
            let _ = tokio::time::timeout(Duration::from_secs(2), e.read_to_string(&mut buf)).await;
        }
        let tail = crate::cli_auth::parse::last_line(&buf).unwrap_or_default();
        return res.map_err(|e| if tail.is_empty() { e } else { format!("{e}: {tail}") });
    }
    res
}

async fn http(a: &Active) -> Result<Vec<String>, String> {
    let headers: serde_json::Map<String, Value> = header(a).into_iter().map(|(k, v)| (k, v.into())).collect();
    let input = json!({ "url": a.url, "headers": headers }).to_string();
    let mut child = Command::new("python3").args(["-c", HTTP_PY]).stdin(Stdio::piped()).stdout(Stdio::piped())
        .stderr(Stdio::null()).kill_on_drop(true).spawn().map_err(|e| format!("Không chạy được python3: {e}"))?;
    if let Some(mut s) = child.stdin.take() { let _ = s.write_all(input.as_bytes()).await; }
    let out = tokio::time::timeout(TIMEOUT, child.wait_with_output()).await
        .map_err(|_| "quá 90 giây không trả lời".to_string())?.map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| "không đọc được kết quả kiểm tra".to_string())?;
    match v["error"].as_str() {
        Some(e) => Err(e.to_string()),
        None => Ok(v["tools"].as_array().map(|t| t.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()),
    }
}

pub async fn test(cfg: &AppConfig, id: &str) -> Result<ProbeResult, AppError> {
    let s = load(cfg);
    let a = match s.custom.iter().find(|c| c.id() == id) {
        Some(c) => match c.resolve(cfg) {
            Ok(a) => a,
            Err(e) => return Ok(fail(e.to_string())),
        },
        None => {
            let p = presets::find(id).ok_or_else(|| AppError::NotFound(format!("Không có MCP {id}.")))?;
            if !super::available(cfg, p) {
                return Ok(fail(format!("Chưa dùng được: {}", p.needs)));
            }
            let a = resolve(cfg, p, &entry_of(&s, id));
            if p.secret_required && a.secret.is_none() {
                return Ok(fail("Cần nhập khóa trước."));
            }
            a
        }
    };
    let started = Instant::now();
    let (tools, error) = match run(&a).await {
        Ok(tools) => (tools, None),
        Err(e) => (vec![], Some(e)),
    };
    let badge = ProbeBadge::new(error.is_none(), tools, started.elapsed().as_millis() as u64);
    probe_cache::put(&a, badge.clone());
    let ProbeBadge { ok, tools, duration_ms, tested_at, slow_codex } = badge;
    Ok(ProbeResult { ok, tools, error, duration_ms, tested_at, slow_codex })
}

/// Gọi thử một server đã sẵn sàng; trả tên các tool hoặc lỗi đã che khóa.
pub async fn run(a: &Active) -> Result<Vec<String>, String> {
    let res = if a.is_http() { http(a).await } else { stdio(a).await };
    // Không để khóa hay giá trị env (có thể là token) lọt vào thông báo lỗi.
    let masks: Vec<&String> = a.secret.iter().chain(a.env.iter().map(|(_, v)| v)).filter(|v| v.len() >= 6).collect();
    res.map_err(|e| masks.iter().fold(e, |e, m| e.replace(m.as_str(), "***")))
}
