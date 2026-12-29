//! Process-group runner spawning CLI binary with live NDJSON parsing & Stop kill.
use crate::config::AppConfig;
use crate::error::AppError;
use crate::runner::{build_command, is_side_effect_tool, looks_rate_limited, parse_line, question::QuestionPrompt, CliEvent, RunSpec};
use std::{process::Stdio, time::Duration};
use tokio::{io::{AsyncBufReadExt, AsyncRead, BufReader}, process::Command, sync::{mpsc, watch}};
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
    if let Some(stdout) = child.stdout.take() { pipe_lines(stdout, false, line_tx.clone()); }
    if let Some(stderr) = child.stderr.take() { pipe_lines(stderr, true, line_tx.clone()); }
    drop(line_tx);
    let mut res = ProcessOutcome::default();
    let mut thinking_buf = String::new();
    let mut stderr_tail = String::new();
    let (mut saw_delta, mut kill_started) = (false, false);
    let mut stitch = crate::api::integrations::stitch::created::CreateWatch::default();
    loop {
        tokio::select! {
            maybe = line_rx.recv() => match maybe {
                Some((is_err, line)) => {
                    if is_err {
                        if looks_rate_limited(&line) && res.rate_limited.is_none() {
                            res.rate_limited = Some((60, line.clone()));
                        }
                        if stderr_tail.len() < 512 { stderr_tail.push_str(&line); stderr_tail.push('\n'); }
                        continue;
                    }
                    stitch.record(config, spec.workspace_id.as_deref(), &line);
                    for ev in parse_line(&spec.cli, &line) {
                        match ev {
                            CliEvent::SessionId(sid) => { if !spec.ephemeral && res.session_id.as_ref() != Some(&sid) { let _ = out_tx.send(StreamSignal::Session(sid.clone())); } res.session_id = Some(sid) }
                            CliEvent::DeltaText(t) => {
                                saw_delta = true;
                                res.had_visible_output = true;
                                res.full_text.push_str(&t);
                                let _ = out_tx.send(StreamSignal::Token(t));
                            }
                            CliEvent::FallbackText(t) if !saw_delta => {
                                res.had_visible_output = true;
                                res.full_text.push_str(&t);
                                let _ = out_tx.send(StreamSignal::Token(t));
                            }
                            CliEvent::FallbackText(_) => {}
                            CliEvent::Thinking(t) => {
                                thinking_buf.push_str(&t);
                                res.had_visible_output = true;
                                let _ = out_tx.send(StreamSignal::Thinking(t));
                            }
                            CliEvent::Question(q) => {
                                res.had_visible_output = true;
                                crate::runner::question::append_tag(&mut res.full_text, &q);
                                let _ = out_tx.send(StreamSignal::Question(q));
                            }
                            CliEvent::Tool { tool_id, name, phase, summary } => {
                                if is_side_effect_tool(&name) { res.had_side_effect = true; }
                                res.had_visible_output = true;
                                let _ = out_tx.send(StreamSignal::Tool { tool_id, name, phase, summary });
                            }
                            CliEvent::Usage { in_tok, out_tok, cost_micro_usd } => {
                                res.usage = Some((in_tok, out_tok, cost_micro_usd));
                                let _ = out_tx.send(StreamSignal::Usage { in_tok, out_tok, cost_micro_usd });
                            }
                            CliEvent::Context(n) => res.context_tokens = Some(n),
                            CliEvent::RateLimited { retry_after, detail } => res.rate_limited = Some((retry_after, detail)),
                            CliEvent::ErrorText(e) => res.fatal = Some(e),
                        }
                    }
                }
                None => break,
            },
            stopped = async { cancel_rx.wait_for(|&v| v).await.is_ok() }, if !kill_started => {
                if stopped {
                    kill_started = true;
                    res.cancelled = true;
                    if let Some(p) = pid { spawn_kill_group(p); }
                }
            }
        }
    }
    let status = child.wait().await.map_err(|e| AppError::Internal(format!("wait {bin}: {e}")))?;
    res.exit_code = status.code();
    if !res.cancelled && !status.success() && res.rate_limited.is_none() && res.fatal.is_none() {
        let msg = stderr_tail.trim();
        res.fatal = Some(if msg.is_empty() { format!("CLI thoát với mã {}", res.exit_code.unwrap_or(-1)) } else { msg.to_string() });
    }
    res.context_tokens = res.context_tokens.or(crate::session::context_size::measure(config, spec, res.session_id.as_deref()).await);
    if !thinking_buf.is_empty() {
        res.full_text = format!("[CASCADE_THINKING]{thinking_buf}[/CASCADE_THINKING]\n{}", res.full_text);
    }
    Ok(res)
}
fn pipe_lines<R: AsyncRead + Unpin + Send + 'static>(r: R, is_err: bool, tx: mpsc::UnboundedSender<(bool, String)>) {
    tokio::spawn(async move {
        let mut lines = BufReader::new(r).lines();
        while let Ok(Some(l)) = lines.next_line().await { let _ = tx.send((is_err, l)); }
    });
}
pub(crate) fn spawn_kill_group(pid: u32) {
    #[cfg(unix)] tokio::spawn(async move {
        let pgid = -(pid as libc::pid_t); unsafe { libc::kill(pgid, libc::SIGTERM); }
        tokio::time::sleep(Duration::from_millis(1500)).await; unsafe { libc::kill(pgid, libc::SIGKILL); }
    });
    #[cfg(windows)] tokio::spawn(async move { let _ = tokio::process::Command::new("taskkill").args(["/F", "/T", "/PID", &pid.to_string()]).output().await; });
}
