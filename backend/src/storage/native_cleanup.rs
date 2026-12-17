//! Xoá 1:1 các phiên CLI gốc (agy, claude, codex) khi xoá Thread hoặc Project trên Cascade.

use super::{delete, inventory, Conversation};
use crate::config::AppConfig;
use crate::db::{cli_session_repo::CliSessionRow, ledger_repo, Db};
use serde::Serialize;

#[derive(Default, Serialize)]
pub struct CleanupReport {
    pub deleted: Vec<String>,
    pub skipped: Vec<String>,
    pub failed: Vec<String>,
}

/// Xoá các phiên CLI gắn với thread; mặc định chỉ xoá phiên do Cascade tạo (`created_by_app`).
pub async fn cleanup_thread_sessions(
    db: &Db,
    config: &AppConfig,
    sessions: &[CliSessionRow],
    include_imported: bool,
) -> CleanupReport {
    let mut report = CleanupReport::default();
    let targets: Vec<&CliSessionRow> = sessions
        .iter()
        .filter(|s| s.created_by_app || include_imported)
        .collect();
    for s in sessions.iter().filter(|s| !s.created_by_app && !include_imported) {
        report.skipped.push(format!("{}:{}", s.cli, s.native_id));
    }
    if targets.is_empty() {
        return report;
    }
    let all = inventory::collect(db, config).await.unwrap_or_default();
    for s in targets {
        let key = format!("{}:{}", s.cli, s.native_id);
        let found: Vec<&Conversation> = all
            .iter()
            .filter(|c| c.cli == s.cli && c.native_id == s.native_id)
            .collect();
        if found.len() > 1 {
            report.failed.push(format!("{key}: trùng id"));
            continue;
        }
        if let Some(c) = found.first() {
            if c.lock == Some("running") {
                report.failed.push(format!("{key}: phiên đang chạy"));
                continue;
            }
            if let Err(err) = delete::remove(config, c).await {
                report.failed.push(format!("{key}: {err}"));
                continue;
            }
        }
        let (cli, nid) = (s.cli.clone(), s.native_id.clone());
        let _ = db.run(move |conn| ledger_repo::forget(conn, &cli, &nid)).await;
        report.deleted.push(key);
    }
    report
}
