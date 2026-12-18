//! Trạng thái đăng nhập của 3 CLI, đọc bằng lệnh status của chính từng CLI; nhớ 60 giây.
//! Cascade không đọc tệp đăng nhập hay token nào (điều khoản: `.ai/REPORT-tos-cli.html`).

pub mod api_key;
pub mod codex_login;
pub mod parse;

use crate::config::AppConfig;
use crate::error::AppError;
use crate::orchestrator::router::RouteCandidate;
use parse::AuthState;
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::process::Command;
use tokio::sync::Mutex;

const TTL: Duration = Duration::from_secs(60);
const TIMEOUT: Duration = Duration::from_secs(15);

static CACHE: Mutex<Option<(Instant, Vec<AuthState>)>> = Mutex::const_new(None);

struct Output { code: Option<i32>, stdout: String, all: String }

async fn run(config: &AppConfig, cli: &str, bin: &str, args: &[&str]) -> Result<Output, String> {
    let mut cmd = Command::new(bin);
    cmd.args(args).stdin(Stdio::null()).kill_on_drop(true);
    api_key::apply_env(config, cli, &mut cmd);
    let out = tokio::time::timeout(TIMEOUT, cmd.output()).await
        .map_err(|_| "Lệnh kiểm tra đăng nhập chạy quá 15 giây.".to_string())?
        .map_err(|e| format!("Không chạy được {bin}: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let all = format!("{stdout}\n{}", String::from_utf8_lossy(&out.stderr));
    Ok(Output { code: out.status.code(), stdout, all })
}

fn unknown(cli: &str, error: String) -> AuthState {
    AuthState { cli: cli.into(), error: Some(error), ..Default::default() }
}

async fn probe(config: &AppConfig) -> Vec<AuthState> {
    let (claude, codex, agy) = tokio::join!(
        run(config, "claude", &config.claude_bin, &["auth", "status", "--json"]),
        run(config, "codex", &config.codex_bin, &["login", "status"]),
        run(config, "agy", &config.agy_bin, &["login", "--status"]),
    );
    vec![
        agy.map_or_else(|e| unknown("agy", e), |o| parse::agy(o.code, &o.all)),
        claude.map_or_else(|e| unknown("claude", e), |o| parse::claude(&o.stdout)),
        codex.map_or_else(|e| unknown("codex", e), |o| parse::codex(&o.all)),
    ]
}

/// `force`: bỏ qua bộ nhớ 60 giây, vd sau khi đăng nhập xong hay bấm "Kiểm tra lại".
pub async fn check(config: &AppConfig, force: bool) -> Vec<AuthState> {
    let mut cache = CACHE.lock().await;
    if let Some((at, items)) = cache.as_ref() {
        if !force && at.elapsed() < TTL {
            return items.clone();
        }
    }
    let items = probe(config).await;
    *cache = Some((Instant::now(), items.clone()));
    items
}

pub async fn invalidate() { *CACHE.lock().await = None; }

fn logged_out(states: &[AuthState], cli: &str) -> bool {
    states.iter().any(|s| s.cli == cli && s.logged_in == Some(false))
}

/// Chọn tay một CLI chưa đăng nhập thì báo ngay; chế độ Tự động bỏ qua CLI chưa đăng nhập.
/// "Không rõ" không bị chặn. Trước khi chặn, kiểm lại một lần để không chặn nhầm vì bộ nhớ cũ.
pub async fn keep_logged_in(config: &AppConfig, req_cli: &str, candidates: Vec<RouteCandidate>) -> Result<Vec<RouteCandidate>, AppError> {
    let mut states = check(config, false).await;
    if candidates.iter().any(|c| logged_out(&states, &c.cli)) {
        states = check(config, true).await;
    }
    if req_cli != "auto" && logged_out(&states, req_cli) {
        return Err(AppError::BadRequest(format!(
            "{req_cli} chưa đăng nhập. Mở hộp Quản lý CLI trên thanh trên cùng để đăng nhập, hoặc chọn CLI khác."
        )));
    }
    let kept: Vec<RouteCandidate> = candidates.into_iter().filter(|c| !logged_out(&states, &c.cli)).collect();
    if kept.is_empty() {
        return Err(AppError::BadRequest("Chưa có CLI nào sẵn sàng: hãy đăng nhập ít nhất một CLI trong hộp Quản lý CLI.".into()));
    }
    Ok(kept)
}
