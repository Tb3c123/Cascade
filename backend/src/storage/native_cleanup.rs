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
    // Kiểm kê lỗi: không biết tệp còn hay mất, nên giữ nguyên sổ và báo thất bại.
    let all = match inventory::collect(db, config).await {
        Ok(all) => all,
        Err(e) => {
            report.failed.extend(targets.iter().map(|s| format!("{}:{}: không kiểm kê được: {e}", s.cli, s.native_id)));
            return report;
        }
    };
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
        // Không thấy trong kiểm kê chỉ tính là đã xoá khi trên đĩa thật sự không còn tệp.
        if found.is_empty() {
            match inventory::on_disk(config, &s.cli, &s.native_id) {
                Ok(false) => {}
                Ok(true) => { report.failed.push(format!("{key}: tệp còn nhưng không đọc được")); continue; }
                Err(e) => { report.failed.push(format!("{key}: không kiểm kê được: {e}")); continue; }
            }
        }
        let (cli, nid) = (s.cli.clone(), s.native_id.clone());
        let _ = db.run(move |conn| ledger_repo::forget(conn, &cli, &nid)).await;
        report.deleted.push(key);
    }
    report
}
