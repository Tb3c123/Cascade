//! One-click ephemeral context checkpoint & native session rotation (anti-bloat).
use crate::auth::{random_hex, unix_now};
use crate::db::{run_repo, thread_repo::{self, ThreadRow}};
use crate::error::AppError;
use crate::orchestrator::settings::load_settings;
use crate::runner::process::{run_cli_process, StreamSignal};
use crate::runner::RunSpec;
use crate::state::AppState;
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::{mpsc, watch};

#[derive(Clone, Debug, Serialize)]
pub struct RolloverResult {
    pub checkpoint_ref: String,
    pub summary_lines: Vec<String>,
    pub new_thread: Option<ThreadRow>,
    pub reset_clis: Vec<String>,
}

pub async fn execute_rollover(
    st: &AppState,
    thread: &ThreadRow,
    cli_filter: Option<&str>,
    create_new_thread: bool,
) -> Result<RolloverResult, AppError> {
    let tid = thread.id.clone();
    let (recent, settings) = st
        .db
        .run(move |conn| Ok((run_repo::recent_messages(conn, &tid, None, 20)?, load_settings(conn)?)))
        .await?;
    let mut summary = try_ephemeral_summary(st, thread, &settings.background_tier, &recent).await;
    if summary.is_empty() {
        summary = recent
            .iter()
            .rev()
            .take(8)
            .rev()
            .map(|m| {
                let who = m.cli.as_deref().unwrap_or(&m.role);
                let txt: String = m.content.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
                format!("- [{who}] {txt}")
            })
            .collect();
    }
    if summary.is_empty() {
        summary.push("- Chưa có nội dung hội thoại trước đó.".into());
    }
    summary = summary.iter().flat_map(|s| s.lines()).take(20).map(str::to_string).collect();
    let rdir = st.config.data_dir.join("runs").join(&thread.id);
    fs::create_dir_all(&rdir).map_err(|e| AppError::Internal(format!("mkdir runs: {e}")))?;
    let mut md = vec![
        format!("# Checkpoint: {} ({})", thread.title.replace(['\n', '\r'], " "), unix_now()),
        String::new(),
        "## Summary".to_string(),
    ];
    md.extend(summary.clone());
    md.truncate(40);
    fs::write(rdir.join("checkpoint.md"), md.join("\n") + "\n")
        .map_err(|e| AppError::Internal(format!("write checkpoint.md: {e}")))?;
    let ws_dir = st.config.data_dir.join("workspaces").join(thread.workspace_id.as_deref().unwrap_or("sandbox"));
    fs::create_dir_all(&ws_dir).map_err(|e| AppError::Internal(format!("mkdir workspace context: {e}")))?;
    fs::write(ws_dir.join("context.md"), md.join("\n") + "\n")
        .map_err(|e| AppError::Internal(format!("write context.md: {e}")))?;
    let new_thread = if create_new_thread {
        let now = unix_now();
        Some(ThreadRow {
            id: format!("thr_{}", random_hex::<8>()?),
            title: format!("{} (Tiếp nối)", thread.title.trim_end_matches(" (Tiếp nối)")),
            parent_thread_id: Some(thread.id.clone()), checkpoint_summary: Some(summary.join("\n")),
            created_at: now, updated_at: now, ..thread.clone()
        })
    } else { None };
    let to_save = new_thread.clone();
    let tid_reset = thread.id.clone();
    let filter_owned = cli_filter.map(str::to_string);
    let reset_clis = st
        .db
        .run(move |conn| {
            let tx = conn.unchecked_transaction().map_err(|e| AppError::Internal(format!("rollover transaction: {e}")))?;
            if let Some(nt) = to_save { thread_repo::create_thread(&tx, &nt)?; }
            let reset = crate::db::cli_session_repo::reset_app_cli_sessions(&tx, &tid_reset, filter_owned.as_deref())?;
            tx.commit().map_err(|e| AppError::Internal(format!("commit rollover: {e}")))?;
            Ok(reset)
        })
        .await?;
    Ok(RolloverResult {
        checkpoint_ref: format!("runs/{}/checkpoint.md", thread.id),
        summary_lines: summary,
        new_thread,
        reset_clis,
    })
}

async fn try_ephemeral_summary(
    st: &AppState,
    thread: &ThreadRow,
    bg_tier: &str,
    recent: &[crate::db::thread_repo::MessageRow],
) -> Vec<String> {
    if recent.is_empty() {
        return vec![];
    }
    let transcript: String = recent
        .iter()
        .map(|m| format!("[{}]: {}", m.cli.as_deref().unwrap_or(&m.role), m.content.chars().take(300).collect::<String>()))
        .collect::<Vec<_>>()
        .join("\n");
    let prompt = format!(
        "Tóm tắt hội thoại sau thành 5–10 gạch đầu dòng tiếng Việt ngắn gọn (quyết định đã chốt, tệp đã chạm, bước tiếp):\n{transcript}"
    );
    let cli = if thread.preferred_cli == "codex" { "codex" } else { "claude" };
    let spec = RunSpec {
        thread_id: thread.id.clone(), workspace_id: thread.workspace_id.clone(),
        cli: cli.into(),
        model: if cli == "codex" { "gpt-6-luna".into() } else { "haiku".into() },
        effort: if bg_tier == "light" { "low".into() } else { "medium".into() },
        execution_mode: "plan".into(),
        cwd: PathBuf::from(thread.workspace_path.as_deref().unwrap_or("/tmp")),
        attach_shared_dir: false,
        native_session_id: None,
        thread_title: thread.title.clone(),
        prompt,
        ephemeral: true,
        bwrap_ready: st.bwrap_ready,
        dispatch_depth: 1,
        internal_token: String::new(), run_id: String::new(), message_id: String::new(),
    };
    let (_tx_c, rx_c) = watch::channel(false);
    let (tx_s, _rx_s) = mpsc::unbounded_channel::<StreamSignal>();
    let fut = run_cli_process(&st.config, &spec, rx_c, tx_s);
    let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(12), fut).await else {
        return vec![];
    };
    out.full_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| if l.starts_with('-') { l.to_string() } else { format!("- {l}") })
        .take(15)
        .collect()
}
