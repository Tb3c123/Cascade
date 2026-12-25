//! Route Teams Room: phía Host (cookie) và phía Peer (cookie Host hoặc Bearer, có CORS).
mod cors;
mod host;
mod input;
mod joined;
mod peer;
mod posts;
mod tasks;
mod ws;

use crate::state::AppState;
use axum::routing::{delete, get, patch, post};
use axum::Router;
use cors::shared;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/rooms", get(host::list).post(host::create))
        .route("/api/rooms/:id", delete(host::remove))
        .route("/api/rooms/:id/invite", post(host::invite))
        .route("/api/rooms/joined", post(joined::save))
        .route("/api/rooms/joined/:id", delete(joined::remove))
        .route("/api/rooms/:id/join", shared(post(peer::join)))
        .route("/api/rooms/:id/snapshot", shared(get(peer::snapshot)))
        .route("/api/rooms/:id/channels", shared(post(posts::channel)))
        .route("/api/rooms/:id/messages", shared(post(posts::message)))
        .route("/api/rooms/:id/tasks", shared(post(tasks::create)))
        .route("/api/rooms/:id/tasks/:task_id", shared(patch(tasks::update)))
        .route("/ws/rooms/:id", get(ws::upgrade))
}
