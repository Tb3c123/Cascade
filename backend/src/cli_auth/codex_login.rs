//! Đăng nhập codex bằng mã thiết bị: chạy `codex login --device-auth`, hiện URL của OpenAI và mã một lần.
//! Người dùng đăng nhập trên trang OpenAI; Cascade không nhận hay chuyển tiếp mật khẩu, mã hay token.
//! Lưu ý: codex xoá phiên cũ ngay khi lệnh bắt đầu, nên phải xác nhận khi đang đăng nhập.

use super::{check, invalidate, parse};
use crate::error::AppError;
use crate::state::AppState;
use serde::Serialize;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot};

/// codex cho mã sống 15 phút; chờ thêm một chút để nó tự báo hết hạn.
const LIFETIME: Duration = Duration::from_secs(15 * 60 + 30);
const MAX_BUF: usize = 16 * 1024;

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct LoginView {
    /// `idle`, `starting`, `waiting`, `done`, `failed`, `cancelled`.
    pub state: String,
    pub url: Option<String>,
    pub code: Option<String>,
    pub expires_at: Option<i64>,
    pub message: Option<String>,
}

struct Job { view: LoginView, cancel: Option<oneshot::Sender<()>> }

static JOB: Mutex<Option<Job>> = Mutex::new(None);

fn with_job<T>(f: impl FnOnce(&mut Option<Job>) -> T) -> T { f(&mut JOB.lock().unwrap_or_else(|e| e.into_inner())) }

pub fn view() -> LoginView {
    with_job(|j| j.as_ref().map(|j| j.view.clone())).unwrap_or(LoginView { state: "idle".into(), ..Default::default() })
}

pub(crate) fn running(v: &LoginView) -> bool { matches!(v.state.as_str(), "starting" | "waiting") }

fn update(f: impl FnOnce(&mut LoginView)) { with_job(|j| if let Some(j) = j.as_mut() { f(&mut j.view) }); }

pub fn cancel() -> LoginView {
    with_job(|j| if let Some(tx) = j.as_mut().and_then(|j| j.cancel.take()) { let _ = tx.send(()); });
    view()
}

pub(crate) async fn codex_busy(st: &AppState) -> Result<bool, AppError> {
    st.db.run(|conn| conn.query_row(
        "SELECT COUNT(*) FROM messages WHERE role = 'assistant' AND cli = 'codex' AND status IN ('pending','streaming')",
        [], |r| r.get::<_, i64>(0),
    ).map(|n| n > 0).map_err(|e| AppError::Internal(format!("đếm lượt codex: {e}")))).await
}

fn pipe(reader: impl AsyncRead + Unpin + Send + 'static, tx: mpsc::UnboundedSender<String>) {
    tokio::spawn(async move {
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(l)) = lines.next_line().await { if tx.send(l).is_err() { break; } }
    });
}

/// Bắt đầu (hoặc trả về job đang chạy). `confirm` bắt buộc khi codex đang đăng nhập.
pub async fn start(st: &AppState, confirm: bool) -> Result<LoginView, AppError> {
    let now = view();
    if running(&now) { return Ok(now); }
    let current = check(&st.config, true).await;
    if !confirm && current.iter().any(|s| s.cli == "codex" && s.logged_in == Some(true)) {
        return Err(AppError::Conflict("codex đang đăng nhập. Bắt đầu lại sẽ đăng xuất phiên hiện tại ngay; hãy xác nhận để tiếp tục.".into()));
    }
    if codex_busy(st).await? {
        return Err(AppError::Conflict("Đang có lượt chạy codex. Chờ lượt đó xong rồi đăng nhập lại.".into()));
    }
    let mut child = Command::new(&st.config.codex_bin).args(["login", "--device-auth"])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true)
        .spawn().map_err(|e| AppError::Conflict(format!("Không chạy được codex: {e}")))?;
    let (tx, mut rx) = mpsc::unbounded_channel();
    if let Some(o) = child.stdout.take() { pipe(o, tx.clone()); }
    if let Some(e) = child.stderr.take() { pipe(e, tx); }
    let (cancel_tx, mut cancel_rx) = oneshot::channel();
    with_job(|j| *j = Some(Job { view: LoginView { state: "starting".into(), ..Default::default() }, cancel: Some(cancel_tx) }));
    tokio::spawn(async move {
        let mut buf = String::new();
        let deadline = tokio::time::sleep(LIFETIME);
        tokio::pin!(deadline);
        let outcome = loop {
            tokio::select! {
                line = rx.recv() => match line {
                    Some(l) => {
                        if buf.len() < MAX_BUF { buf.push_str(&l); buf.push('\n'); }
                        let (url, code) = parse::device_prompt(&buf);
                        update(|v| if v.state == "starting" && url.is_some() && code.is_some() {
                            (v.state, v.url, v.code) = ("waiting".into(), url, code);
                            v.expires_at = Some(crate::auth::unix_now() + 15 * 60);
                        });
                    }
                    None => break child.wait().await.ok().map(|s| s.success()),
                },
                _ = &mut cancel_rx => { let _ = child.kill().await; break None; }
                _ = &mut deadline => { let _ = child.kill().await; break Some(false); }
            }
        };
        let code = view().code;
        // Câu báo lỗi lấy từ dòng cuối; bỏ đi nếu nó lỡ chứa mã một lần.
        let msg = parse::last_line(&buf).filter(|m| code.as_deref().is_none_or(|c| !m.contains(c)));
        update(|v| {
            (v.code, v.url) = (None, None);
            v.state = match outcome { Some(true) => "done", Some(false) => "failed", None => "cancelled" }.into();
            v.message = if outcome == Some(false) { msg } else { None };
        });
        with_job(|j| if let Some(j) = j.as_mut() { j.cancel = None });
        invalidate().await;
    });
    // Đợi tối đa 10 giây cho tới khi có URL và mã (hoặc lệnh kết thúc).
    for _ in 0..50 {
        if view().state != "starting" { break; }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Ok(view())
}
