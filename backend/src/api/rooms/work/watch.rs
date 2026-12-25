//! Chạy lượt chat ở nền, gộp tiến độ mỗi 2 giây rồi chốt kết quả vào Run và Issue.
use super::{publish_issue, publish_run, report};
use crate::api::integrations::share::sanitize_html;
use crate::auth::unix_now;
use crate::db::rooms::err;
use crate::db::rooms::work::{self, runs, runs::Run};
use crate::error::AppError;
use crate::orchestrator::turn_start::{start_turn, TurnReq};
use crate::runner::stream::SseEnvelope;
use crate::state::AppState;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;

const FLUSH_EVERY: Duration = Duration::from_secs(2);
const MAX_STEPS: usize = 50;
const MAX_SUMMARY: usize = 2000;

#[derive(Default)]
struct Progress {
    steps: Vec<Value>,
    error: String,
    dirty: bool,
}

impl Progress {
    /// Chỉ giữ tên công cụ và pha, không giữ output. Trả `true` khi lượt chạy đã kết thúc.
    fn take(&mut self, e: &SseEnvelope) -> bool {
        if e.event == "tool" {
            let step = json!({ "tool_id": e.data["tool_id"], "name": e.data["name"], "phase": e.data["phase"] });
            match self.steps.iter_mut().find(|s| !step["tool_id"].is_null() && s["tool_id"] == step["tool_id"]) {
                Some(old) => old["phase"] = step["phase"].clone(),
                None => self.steps.push(step),
            }
            if self.steps.len() > MAX_STEPS { self.steps.remove(0); }
            self.dirty = true;
        }
        if e.event == "error" {
            self.error = e.data["message"].as_str().unwrap_or("Lượt chạy lỗi.").to_string();
        }
        e.event == "done" || e.event == "error"
    }
}

async fn flush(st: &AppState, run: &mut Run, p: &mut Progress) {
    if !std::mem::take(&mut p.dirty) { return; }
    run.progress_json = Value::from(p.steps.clone()).to_string();
    let row = run.clone();
    if st.db.run(move |c| runs::save(c, &row)).await.is_ok() {
        publish_run(st, run);
    }
}

async fn follow(st: &AppState, run: &mut Run, p: &mut Progress) -> Result<(), AppError> {
    let (replay, mut rx, mut finished) = st.runs.subscribe(&run.thread_id, &run.run_id, None)?;
    for e in &replay {
        finished |= p.take(e);
    }
    let mut tick = tokio::time::interval(FLUSH_EVERY);
    while !finished {
        tokio::select! {
            got = rx.recv() => match got {
                Ok(e) => finished = p.take(&e),
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            },
            _ = tick.tick() => {
                flush(st, run, p).await;
                // Phòng khi sự kiện cuối bị trôi khỏi bộ đệm.
                finished = st.runs.subscribe(&run.thread_id, &run.run_id, None).map_or(true, |s| s.2);
            }
        }
    }
    flush(st, run, p).await;
    Ok(())
}

async fn launch(st: &AppState, run: &mut Run, prompt: String, p: &mut Progress) -> Result<(), AppError> {
    let req = TurnReq { content: prompt, ..TurnReq::default() };
    run.run_id = start_turn(st.clone(), run.thread_id.clone(), req).await?.run_id;
    let row = run.clone();
    let cancel = st
        .db
        .run(move |c| {
            runs::save(c, &row)?;
            Ok(runs::get(c, &row.room_id, &row.id)?.cancel_requested)
        })
        .await?;
    // Lệnh dừng tới trước khi có run_id.
    if cancel { st.runs.stop(&run.thread_id, &run.run_id); }
    publish_run(st, run);
    follow(st, run, p).await
}

async fn finish(st: &AppState, mut run: Run, failure: String) -> Result<(), AppError> {
    let (thread_id, run_id) = (run.thread_id.clone(), run.run_id.clone());
    let (content, status, cwd) = st
        .db
        .run(move |c| {
            let sql = "SELECT m.content, m.status, COALESCE(t.workspace_path, '') FROM messages m
                JOIN threads t ON t.id = m.thread_id WHERE m.thread_id = ?1 AND m.run_id = ?2 AND m.role = 'assistant'";
            let found = c.query_row(sql, [&thread_id, &run_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)));
            match found {
                Err(rusqlite::Error::QueryReturnedNoRows) => Ok(Default::default()),
                other => other.map_err(err),
            }
        })
        .await?;
    run.status = match status.as_str() { "complete" => "completed", "cancelled" => "cancelled", _ => "failed" }.into();
    if run.status == "failed" {
        run.error = sanitize_html(if failure.is_empty() { "Lượt chạy không hoàn tất." } else { &failure });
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
            let mut issue = work::get(c, &row.room_id, &row.issue_id)?;
            // Agent không tự chốt `done`; người đã chốt thì giữ nguyên.
            if row.status == "completed" && issue.status != "done" {
                issue.status = "in_review".into();
                if !row.branch.is_empty() { issue.branch = row.branch.clone(); }
            } else if issue.status == "in_progress" {
                issue.status = "todo".into();
            }
            if !row.artifact_id.is_empty() {
                issue.report_url = format!("/api/rooms/{}/artifacts/{}", row.room_id, row.artifact_id);
            }
            issue.updated_at = unix_now();
            work::update(c, &issue)?;
            Ok(issue)
        })
        .await?;
    publish_run(st, &run);
    publish_issue(st, &issue);
    Ok(())
}

pub async fn drive(st: AppState, mut run: Run, prompt: String) {
    let mut p = Progress::default();
    if let Err(e) = launch(&st, &mut run, prompt, &mut p).await {
        p.error = e.to_string();
    }
    if let Err(e) = finish(&st, run, p.error).await {
        tracing::warn!("Không chốt được lượt Agent: {e}");
    }
}
