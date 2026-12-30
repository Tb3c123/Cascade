//! Process-group runner spawning CLI binary with live NDJSON parsing & Stop kill.
use crate::config::AppConfig;
use crate::error::AppError;
use crate::runner::{build_command, process_kill::GRACE, process_sink::Sink, question::QuestionPrompt, RunSpec};
use crate::skills::live::{SkillHit, Watcher};
use std::{process::Stdio, time::Duration};
use tokio::{io::{AsyncBufReadExt, AsyncRead, BufReader}, process::Command, sync::{mpsc, watch}, task::JoinHandle, time::{sleep_until, timeout, Instant}};
pub(crate) use crate::runner::process_kill::spawn_kill_group;

/// Sau SIGKILL mà stdout vẫn mở (tiến trình lọt lưới còn giữ ống) thì thôi đọc, để không giữ khóa của lượt.
const DRAIN: Duration = Duration::from_millis(1000);
const REAP: Duration = Duration::from_secs(2);

#[derive(Default, Debug)]
pub struct ProcessOutcome {
    pub cancelled: bool,
    pub exit_code: Option<i32>,
    pub full_text: String,
    pub session_id: Option<String>,
    pub usage: Option<(i64, i64, i64)>,
    pub context_tokens: Option<i64>,
    pub rate_limited: Option<(u64, String)>,
    pub fatal: Option<String>,
    pub had_visible_output: bool,
    pub had_side_effect: bool,
}
#[derive(Clone, Debug)]
pub enum StreamSignal {
    Token(String),
    Thinking(String),
    Tool { tool_id: String, name: String, phase: String, summary: String },
    Question(QuestionPrompt), Session(String),
    Usage { in_tok: i64, out_tok: i64, cost_micro_usd: i64 },
    /// CLI vừa mở một `SKILL.md`.
    Skill(SkillHit),
    /// Có dòng ra nhưng không có gì để hiển thị: chỉ cho đồng hồ biết CLI còn sống.
    Alive,
}
pub async fn run_cli_process(
    config: &AppConfig,
    spec: &RunSpec,
    mut cancel_rx: watch::Receiver<bool>,
    out_tx: mpsc::UnboundedSender<StreamSignal>,
) -> Result<ProcessOutcome, AppError> {
    let (bin, mut args) = build_command(config, spec)?;
    let mut cmd = Command::new(&bin);
    let _mcp_guard = crate::orchestrator::context_bridge::prepare_mcp_and_env(config, spec, &mut cmd, &mut args);
    cmd.args(&args)
        .current_dir(&spec.cwd)
        .env("AGY_DISPATCH_DEPTH", (spec.dispatch_depth + 1).to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Container tạo lại là mất ~/.gitconfig; dùng cấu hình chung để cả ba CLI có cùng tên và đăng nhập Git.
    let git_cfg = config.shared_dir.join("git/gitconfig");
    let own = std::env::var("HOME").is_ok_and(|h| std::path::Path::new(&h).join(".gitconfig").exists());
    if !own && !spec.is_restricted() && std::env::var_os("GIT_CONFIG_GLOBAL").is_none() && git_cfg.is_file() { cmd.env("GIT_CONFIG_GLOBAL", git_cfg); }
    crate::cli_auth::api_key::apply_env(config, &spec.cli, &mut cmd);
    if spec.cli == "claude" && spec.execution_mode == "turbo" { cmd.env("IS_SANDBOX", "1"); } // claude từ chối bỏ hỏi duyệt khi chạy root, trừ khi biết mình nằm trong container.
    #[cfg(unix)]
    unsafe { cmd.pre_exec(|| { libc::setsid(); Ok(()) }); }
    if *cancel_rx.borrow() { return Ok(ProcessOutcome { cancelled: true, ..Default::default() }); }
    let mut child = cmd.spawn().map_err(|e| AppError::Internal(format!("spawn {bin}: {e}")))?;
    let pid = child.id();
    let (line_tx, mut line_rx) = mpsc::unbounded_channel::<(bool, String)>();
    let out_reader = child.stdout.take().map(|r| pipe_lines(r, false, line_tx.clone()));
    let err_reader = child.stderr.take().map(|r| pipe_lines(r, true, line_tx.clone()));
    drop(line_tx);
    let mut sink = Sink::new(spec, out_tx);
    let mut skills = Watcher::new(config, spec);
    let mut stitch = crate::api::integrations::stitch::created::CreateWatch::default();
    let (mut watching, mut give_up) = (true, None::<Instant>);
    loop {
        tokio::select! {
            maybe = line_rx.recv() => match maybe {
                Some((true, line)) => sink.stderr(&line),
                Some((false, line)) => {
                    stitch.record(config, spec.workspace_id.as_deref(), &line);
                    // Đọc dòng gốc: phần tóm tắt công cụ đã cắt 120 ký tự nên có thể mất đường dẫn skill.
                    for hit in skills.record(&line) { sink.skill(hit); }
                    sink.stdout(&line);
                }
                None => break,
            },
            stopped = async { cancel_rx.wait_for(|&v| v).await.is_ok() }, if watching => {
                watching = false;
                if stopped {
                    sink.res.cancelled = true;
                    if let Some(p) = pid { spawn_kill_group(p); }
                    give_up = Some(Instant::now() + GRACE + DRAIN);
                }
            }
            _ = sleep_until(give_up.unwrap_or_else(Instant::now)), if give_up.is_some() => break,
        }
    }
    let lost = |e: std::io::Error| AppError::Internal(format!("wait {bin}: {e}"));
    let status = if sink.res.cancelled {
        for reader in [out_reader, err_reader].into_iter().flatten() { reader.abort(); }
        timeout(REAP, child.wait()).await.ok().transpose().map_err(lost)?
    } else {
        Some(child.wait().await.map_err(lost)?)
    };
    let mut res = sink.finish(status);
    res.context_tokens = res.context_tokens.or(crate::session::context_size::measure(config, spec, res.session_id.as_deref()).await);
    Ok(res)
}

fn pipe_lines<R: AsyncRead + Unpin + Send + 'static>(r: R, is_err: bool, tx: mpsc::UnboundedSender<(bool, String)>) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut lines = BufReader::new(r).lines();
        while let Ok(Some(l)) = lines.next_line().await { let _ = tx.send((is_err, l)); }
    })
}
