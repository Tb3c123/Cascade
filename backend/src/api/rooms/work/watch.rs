//! Chạy lượt chat ở nền, gộp tiến độ mỗi 2 giây (phần chốt kết quả ở `settle`).
use super::{publish_run, settle::finish};
use crate::db::rooms::work::{runs, runs::Run};
use crate::error::AppError;
use crate::orchestrator::turn_start::{start_turn, TurnReq};
use crate::runner::stream::SseEnvelope;
use crate::state::AppState;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;

const FLUSH_EVERY: Duration = Duration::from_secs(2);
const MAX_STEPS: usize = 50;

#[derive(Default)]
pub(crate) struct Progress {
    steps: Vec<Value>,
    error: String,
    dirty: bool,
}

impl Progress {
    /// Chỉ giữ tên công cụ và pha, không giữ output. Trả `true` khi lượt chạy đã kết thúc.
    pub(crate) fn take(&mut self, e: &SseEnvelope) -> bool {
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

    /// Tên công cụ theo thứ tự, để máy Member gửi về Host.
    pub(crate) fn names(&self) -> Vec<String> {
        self.steps.iter().filter_map(|s| s["name"].as_str().map(str::to_string)).collect()
    }

    pub(crate) fn error(&self) -> &str {
        &self.error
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

pub async fn drive(st: AppState, mut run: Run, prompt: String) {
    let mut p = Progress::default();
    if let Err(e) = launch(&st, &mut run, prompt, &mut p).await {
        p.error = e.to_string();
    }
    if let Err(e) = finish(&st, run, p.error).await {
        tracing::warn!("Không chốt được lượt Agent: {e}");
    }
}
