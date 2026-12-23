//! Mọi route Bàn tròn: công khai (đăng nhập) và nội bộ (MCP, `x-internal-token`).
use super::{crew, crew_internal, crew_merge};
use crate::state::AppState;
use axum::routing::{get, post};
use axum::Router;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/threads/:id/crew", get(crew::get_crew))
        .route("/api/threads/:id/crew/propose", post(crew::propose))
        .route("/api/threads/:id/crew/approve", post(crew::approve))
        .route("/api/threads/:id/crew/messages", post(crew::post_message))
        .route("/api/threads/:id/crew/members/:name", post(crew::update_member))
        .route("/api/threads/:id/crew/merge", post(crew_merge::merge))
        .route("/internal/crew/propose", post(crew_internal::propose))
        .route("/internal/crew/send", post(crew_internal::send))
        .route("/internal/crew/member", post(crew_internal::member))
        .route("/internal/crew/status", post(crew_internal::status))
}
