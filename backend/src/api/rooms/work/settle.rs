//! Chốt kết quả lượt Agent vào Run và Issue; lưu báo cáo nếu có.
use super::{publish_issue, publish_run, report};
use crate::api::integrations::share::sanitize_html;
use crate::auth::unix_now;
use crate::db::rooms::err;
use crate::db::rooms::work::{self, runs, runs::Run};
use crate::error::AppError;
use crate::rooms::git_target::head;
use crate::state::AppState;

const MAX_SUMMARY: usize = 2000;

/// `(nội dung trả lời, trạng thái, thư mục làm việc)` của một lượt chat; rỗng nếu chưa có tin trả lời.
pub(crate) async fn outcome(st: &AppState, thread_id: &str, run_id: &str) -> Result<(String, String, String), AppError> {
    let (thread_id, run_id) = (thread_id.to_string(), run_id.to_string());
    st.db
        .run(move |c| {
            let sql = "SELECT m.content, m.status, COALESCE(t.workspace_path, '') FROM messages m
                JOIN threads t ON t.id = m.thread_id WHERE m.thread_id = ?1 AND m.run_id = ?2 AND m.role = 'assistant'";
            let found = c.query_row(sql, [&thread_id, &run_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)));
            match found {
                Err(rusqlite::Error::QueryReturnedNoRows) => Ok(Default::default()),
                other => other.map_err(err),
            }
        })
        .await
}

pub async fn finish(st: &AppState, mut run: Run, failure: String) -> Result<(), AppError> {
    let (content, status, cwd) = outcome(st, &run.thread_id, &run.run_id).await?;
    run.status = match status.as_str() { "complete" => "completed", "cancelled" => "cancelled", _ => "failed" }.into();
    if run.status == "failed" {
        run.error = sanitize_html(if failure.is_empty() { "Lượt chạy không hoàn tất." } else { &failure });
    }
    // Lượt tự nhận: Agent cục bộ có thể đã chuyển sang nhánh `teams/<mã>`.
    if run.agent_id.is_empty() {
        let (branch, _) = head(&cwd).await;
        if !branch.is_empty() { run.branch = branch; }
    }
    let visible = content.split("[CASCADE_").next().unwrap_or("").trim();
    run.summary = sanitize_html(visible).chars().take(MAX_SUMMARY).collect();
    run.artifact_id = report::capture(st, &run, &cwd, &content).await.unwrap_or_else(|e| {
        tracing::warn!("Không lưu được báo cáo của lượt {}: {e}", run.id);
        String::new()
    });
    run.finished_at = Some(unix_now());
    let row = run.clone();
    let issue = st
        .db
        .run(move |c| {
            runs::save(c, &row)?;
            work::settle(c, &row)
        })
        .await?;
    publish_run(st, &run);
    publish_issue(st, &issue);
    Ok(())
}
