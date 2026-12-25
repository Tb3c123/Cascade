//! Route Issue Workspace dưới `/api/rooms/:id`: Issue, bình luận, Agent, lượt chạy, Inbox, báo cáo.
mod agent_input;
mod agents;
mod comments;
mod issues;
mod launch;
mod report;
pub(super) mod runs;
mod views;
mod watch;

use super::cors::shared;
use crate::db::rooms::tasks;
use crate::db::rooms::work::{runs::Run, Issue};
use crate::state::AppState;
use axum::routing::{get, patch, post};
use axum::Router;
use serde_json::json;

/// Phát cả sự kiện việc kiểu cũ để máy chạy 0.24.x vẫn cập nhật trực tiếp.
pub(super) fn publish_issue(st: &AppState, issue: &Issue) {
    st.rooms.publish(&issue.room_id, json!({ "type": "issue_upserted", "issue": issue }));
    st.rooms.publish(&issue.room_id, json!({ "type": "task_upserted", "task": tasks::of_issue(issue) }));
}

fn publish_run(st: &AppState, run: &Run) {
    st.rooms.publish(&run.room_id, json!({ "type": "run_updated", "run": run }));
}

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/rooms/:id/issues", shared(get(issues::list).post(issues::create)))
        .route("/api/rooms/:id/issues/:iid", shared(patch(issues::update)))
        .route("/api/rooms/:id/issues/:iid/comments", shared(get(comments::list).post(comments::create)))
        .route("/api/rooms/:id/issues/:iid/runs", shared(post(runs::start)))
        .route("/api/rooms/:id/runs/:rid/cancel", shared(post(runs::cancel)))
        .route("/api/rooms/:id/agents", shared(get(agents::list).post(agents::create)))
        .route("/api/rooms/:id/agents/:aid", shared(patch(agents::update).delete(agents::remove)))
        .route("/api/rooms/:id/inbox", shared(get(views::inbox)))
        .route("/api/rooms/:id/artifacts/:art_id", shared(get(views::artifact)))
}
