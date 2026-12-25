//! Route Teams Room: phía Host (cookie) và phía Peer (cookie Host hoặc Bearer, có CORS).
mod cors;
mod host;
mod chat;
mod git;
pub(crate) mod input;
mod joined;
mod members;
mod peer;
mod ping_run;
mod posts;
mod snapshot;
mod tasks;
pub(crate) mod work;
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
        .route("/api/rooms/:id/snapshot", shared(get(snapshot::snapshot)))
        .route("/api/rooms/:id/channels", shared(post(posts::channel)))
        .route("/api/rooms/:id/messages", shared(get(chat::list).post(posts::message)))
        .route("/api/rooms/:id/messages/:mid/status", shared(patch(chat::status)))
        .route("/api/rooms/:id/messages/:mid/run", shared(post(ping_run::run)))
        .route("/api/rooms/:id/git", shared(patch(git::update)))
        .route("/api/rooms/:id/tasks", shared(post(tasks::create)))
        .route("/api/rooms/:id/tasks/:task_id", shared(patch(tasks::update)))
        .route("/api/rooms/:id/members/:mid", shared(delete(members::revoke)))
        .route("/ws/rooms/:id", get(ws::upgrade))
        .merge(work::routes())
        .merge(crate::rooms::peer_runtime::routes())
}
