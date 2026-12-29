//! Wrap-up: lưu checkpoint, tạo chat tiếp nối và xoay phiên CLI. Không ghi `context.md`.
use crate::auth::{random_hex, unix_now};
use crate::db::{run_repo, thread_repo::{self, ThreadRow}};
use crate::error::AppError;
use crate::orchestrator::handoff_prompt;
use crate::state::AppState;
use serde::Serialize;
use std::fs;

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
    zero_cost: bool,
) -> Result<RolloverResult, AppError> {
    let tid = thread.id.clone();
    let recent = st.db.run(move |conn| run_repo::recent_messages(conn, &tid, None, 20)).await?;
    let rdir = st.config.data_dir.join("runs").join(&thread.id);
    let note = fs::read_to_string(rdir.join("handoff_note.md")).unwrap_or_default();
    let prompt = handoff_prompt::from_reply(&recent).filter(|_| !zero_cost).unwrap_or_else(|| handoff_prompt::fallback(thread, &recent, &note));
    let summary: Vec<String> = prompt.lines().map(str::to_string).collect();
    fs::create_dir_all(&rdir).map_err(|e| AppError::Internal(format!("mkdir runs: {e}")))?;
    let mut md = vec![
        format!("# Checkpoint: {} ({})", thread.title.replace(['\n', '\r'], " "), unix_now()),
        String::new(),
        "## Summary".to_string(),
    ];
    md.extend(summary.clone());
    fs::write(rdir.join("checkpoint.md"), md.join("\n") + "\n")
        .map_err(|e| AppError::Internal(format!("write checkpoint.md: {e}")))?;
    let new_thread = if create_new_thread {
        let now = unix_now();
        Some(ThreadRow {
            id: format!("thr_{}", random_hex::<8>()?),
            title: crate::session::title::next_part(&thread.title),
            parent_thread_id: Some(thread.id.clone()), checkpoint_summary: Some(summary.join("\n")),
            created_at: now, updated_at: now, archived_at: None, ..thread.clone()
        })
    } else { None };
    if let Some(nt) = new_thread.as_ref().filter(|_| !note.is_empty()) {
        let next = st.config.data_dir.join("runs").join(&nt.id);
        fs::create_dir_all(&next).and_then(|()| fs::write(next.join("handoff_note.md"), &note))
            .map_err(|e| AppError::Internal(format!("chép handoff_note.md: {e}")))?;
    }
    let to_save = new_thread.clone();
    let tid_reset = thread.id.clone();
    let filter_owned = cli_filter.map(str::to_string);
    let reset_clis = st
        .db
        .run(move |conn| {
            let tx = conn.unchecked_transaction().map_err(|e| AppError::Internal(format!("rollover transaction: {e}")))?;
            if let Some(nt) = to_save {
                thread_repo::create_thread(&tx, &nt)?;
                thread_repo::transfer_pin(&tx, &tid_reset, &nt.id, unix_now())?;
                // Chat tiếp nối làm tiếp trên cùng worktree, nên nhận luôn quyền sở hữu nó.
                crate::worktree::store::transfer(&tx, &tid_reset, &nt.id)?;
                // Mapping Issue → chat đi cùng worktree.
                crate::db::rooms::issue_threads::transfer_on_rollover(&tx, &tid_reset, &nt.id, unix_now())?;
            }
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
