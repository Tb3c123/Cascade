//! Dây chuyền vừa chốt: ghi bình luận vào thẻ Kanboard của Thread.
use super::FactorySnapshot;
use crate::db::thread_repo;
use crate::error::AppError;
use crate::state::AppState;
use crate::workspace::kanboard_notify::spawn_kb_comment;
use rusqlite::Connection;

pub fn task_of(conn: &Connection, snap: &FactorySnapshot) -> Result<Option<i64>, AppError> {
    Ok(thread_repo::get_thread(conn, &snap.thread_id)?.and_then(|t| t.kanboard_task_id))
}

pub fn notify(st: &AppState, snap: &FactorySnapshot, task: Option<i64>) {
    if let Some(task_id) = task.filter(|_| snap.status == "done") {
        let note = format!("Software Factory đã chốt: {} ({} bước, {} vòng, thread {}).",
            snap.title, snap.steps.len(), snap.round, snap.thread_id);
        spawn_kb_comment(st.config.clone(), task_id, note);
    }
}
