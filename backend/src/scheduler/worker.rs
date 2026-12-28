//! Vòng lặp nền 30 giây và đường chạy chung cho lịch tới giờ lẫn nút "Chạy ngay".
use super::cron::vn_label;
use super::models::ScheduleRow;
use super::{repo, RunTicket};
use crate::api::thread_create::{create_row, CreateThreadReq};
use crate::auth::unix_now;
use crate::db::thread_repo;
use crate::error::AppError;
use crate::orchestrator::turn_start::{start_turn, StartedTurn, TurnReq};
use crate::state::AppState;
use rusqlite::OptionalExtension;
use std::time::Duration;
use tokio::time::{interval, MissedTickBehavior};

const TICK: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(500);

pub fn spawn_scheduler(st: AppState) {
    let booted = unix_now();
    tokio::spawn(async move {
        match st.db.run(|conn| repo::pause_room_schedules(conn, unix_now())).await {
            Ok(0) => {}
            Ok(n) => tracing::warn!("Đã tạm tắt {n} lịch chạy cũ còn gắn Teams Room."),
            Err(e) => tracing::error!("Không tạm tắt được lịch gắn Teams Room: {e}"),
        }
        match st.db.run(move |conn| repo::recover_interrupted(conn, booted, unix_now())).await {
            Ok(0) => {}
            Ok(n) => tracing::warn!("{n} lịch đang chạy dở bị ngắt do khởi động lại"),
            Err(e) => tracing::error!("Không dọn được lịch chạy dở: {e}"),
        }
        let mut tick = interval(TICK);
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tick.tick().await;
            run_due(&st).await;
        }
    });
}

/// Chạy mọi lịch đã tới giờ. Lịch còn đang chạy thì bỏ qua lần này, không chạy chồng.
pub async fn run_due(st: &AppState) {
    let due = match st.db.run(|conn| repo::list_due(conn, unix_now())).await {
        Ok(rows) => rows,
        Err(e) => return tracing::error!("Không đọc được lịch tới giờ: {e}"),
    };
    for s in due {
        if st.schedules.contains(&s.id) {
            if s.cron_expr.is_some() { skip_occurrence(st, s.id).await; }
            continue;
        }
        let (st, title) = (st.clone(), s.title);
        tokio::spawn(async move {
            if let Err(e) = execute_schedule(st, s.id).await {
                tracing::warn!("Lịch '{title}' không chạy được: {e}");
            }
        });
    }
}

async fn skip_occurrence(st: &AppState, id: String) {
    if let Err(e) = st.db.run(move |conn| {
        let mut s = repo::require(conn, &id)?;
        repo::advance_if_due(&mut s, unix_now());
        repo::save(conn, &s)
    }).await { tracing::error!("Không dời được lịch đang chạy: {e}"); }
}

/// Mở lượt chạy cho lịch rồi trả `thread_id` ngay; phần chờ kết quả chạy nền.
pub async fn execute_schedule(st: AppState, id: String) -> Result<String, AppError> {
    let ticket = st.schedules.acquire(&id)?;
    // Task riêng: người gọi ngắt kết nối giữa chừng cũng không để lại lần chạy treo ở `running`.
    tokio::spawn(launch(st, id, ticket)).await.map_err(|e| AppError::Internal(format!("schedule task: {e}")))?
}

async fn launch(st: AppState, id: String, ticket: RunTicket) -> Result<String, AppError> {
    let sid = id.clone();
    let (sched, run_id) = st.db.run(move |conn| {
        let run_id = repo::mark_run_start(conn, &sid, unix_now())?;
        Ok((repo::require(conn, &sid)?, run_id))
    }).await?;
    match open_turn(&st, &sched).await {
        Ok((thread_id, turn)) => {
            let (sid, rid, tid) = (id.clone(), run_id.clone(), thread_id.clone());
            if let Err(e) = st.db.run(move |conn| repo::attach_thread(conn, &sid, &rid, &tid)).await {
                tracing::error!("Không gắn được chat vào lịch: {e}");
            }
            let tid = thread_id.clone(); tokio::spawn(async move {
                let (status, error) = wait_outcome(&st, &tid, &turn).await;
                finish(&st, id, run_id, status, error).await;
                drop(ticket);
            });
            Ok(thread_id)
        }
        Err(e) => {
            // Chat cố định đang bận là chuyện bình thường, không tính vào chuỗi lỗi.
            let status = if matches!(e, AppError::Conflict(_)) { "skipped" } else { "failed" };
            finish(&st, id, run_id, status, Some(e.to_string())).await;
            Err(e)
        }
    }
}

async fn open_turn(st: &AppState, s: &ScheduleRow) -> Result<(String, StartedTurn), AppError> {
    let mut fixed = None;
    if let Some(tid) = s.thread_id.clone().filter(|_| s.thread_mode == "reuse") {
        fixed = st.db.run(move |conn| thread_repo::get_thread(conn, &tid)).await?.map(|t| t.id);
    }
    let created = fixed.is_none();
    let thread_id = match fixed {
        Some(id) => id,
        None => create_row(st, CreateThreadReq {
            title: if s.thread_mode == "new" { format!("{} · {}", s.title, vn_label(unix_now())) } else { s.title.clone() },
            workspace_id: s.workspace_id.clone(), execution_mode: Some(s.execution_mode.clone()),
            preferred_cli: Some(s.cli.clone()), preferred_tier: Some(s.tier.clone()), kind: "schedule".into(), ..Default::default()
        }).await?.id,
    };
    // Dòng đầu cho CLI biết đây là lịch đang chạy (không đặt lịch lại); lệnh `/` phải đứng đầu tin nên giữ nguyên.
    let content = if s.prompt.starts_with('/') { s.prompt.clone() } else { format!("[Lịch chạy: {}]\n{}", s.title, s.prompt) };
    let (cli, tier, scheduled_mode) = (Some(s.cli.clone()), Some(s.tier.clone()), Some(s.execution_mode.clone()));
    let req = TurnReq { content, cli, tier, scheduled_mode, ..Default::default() };
    match start_turn(st.clone(), thread_id.clone(), req).await {
        Ok(turn) => Ok((thread_id, turn)),
        Err(e) => {
            if created { let _ = st.db.run(move |conn| thread_repo::delete_thread(conn, &thread_id)).await; }
            Err(e)
        }
    }
}

async fn wait_outcome(st: &AppState, thread_id: &str, turn: &StartedTurn) -> (&'static str, Option<String>) {
    while !turn.ch.is_finished() { tokio::time::sleep(POLL).await; }
    let mid = turn.message_id.clone();
    let saved = st.db.run(move |conn| conn.query_row("SELECT status FROM messages WHERE id = ?1", [mid], |r| r.get::<_, String>(0))
        .optional().map_err(|e| AppError::Internal(format!("schedule outcome: {e}")))).await;
    match saved {
        Ok(Some(s)) if s == "complete" => ("success", None),
        Ok(Some(s)) if s == "cancelled" => ("cancelled", None),
        Ok(None) => ("cancelled", Some("Chat đã bị xóa khi đang chạy.".into())),
        _ => {
            let events = st.runs.subscribe(thread_id, &turn.run_id, None).map(|(replay, ..)| replay).unwrap_or_default();
            let msg = events.iter().rev().find(|e| e.event == "error").and_then(|e| e.data["message"].as_str().map(str::to_string));
            ("failed", Some(msg.unwrap_or_else(|| "Lượt chạy lỗi, mở chat để xem chi tiết.".into())))
        }
    }
}

async fn finish(st: &AppState, id: String, run_id: String, status: &'static str, error: Option<String>) {
    let write = st.db.run(move |conn| repo::mark_run_finish(conn, &id, &run_id, status, error.as_deref(), unix_now()));
    if let Err(e) = write.await { tracing::error!("Không ghi được kết quả lịch chạy: {e}"); }
}
