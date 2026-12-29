//! Route Teams Room: phía Host (cookie) và phía Peer (cookie Host hoặc Bearer, có CORS).
mod ai_halt;
mod ai_plan;
mod ai_policy;
mod attachments;
mod channels;
mod cors;
mod host;
mod chat;
mod git;
pub(crate) mod input;
mod joined;
mod local;
mod local_clone;
mod local_threads;
mod members;
mod notifications;
mod peer;
mod ping_run;
mod posts;
pub(crate) mod presence;
mod projects;
mod snapshot;
pub(crate) mod work;
mod ws;

use crate::state::AppState;
use axum::extract::DefaultBodyLimit;
use axum::routing::{delete, get, patch, post, put};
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
        .route("/api/rooms/:id/channels", shared(post(channels::create)))
        .route("/api/rooms/:id/channels/:cid", shared(patch(channels::update)))
        .route("/api/rooms/:id/ai-halt", shared(post(ai_halt::halt).delete(ai_halt::resume)))
        .route("/api/rooms/:id/presence", shared(patch(presence::update)))
        .route("/api/rooms/:id/messages", shared(get(chat::list).post(posts::message)))
        .route("/api/rooms/:id/messages/:mid/status", shared(patch(chat::status)))
        .route("/api/rooms/:id/messages/:mid/run", shared(post(ping_run::run)))
        .route(
            "/api/rooms/:id/attachments",
            shared(post(attachments::upload).layer(DefaultBodyLimit::max(attachments::MAX_IMAGE))),
        )
        .route("/api/rooms/:id/attachments/:aid", shared(get(attachments::download)))
        .route("/api/rooms/:id/git", shared(patch(git::update)))
        .route("/api/rooms/:id/projects", shared(post(projects::create)))
        .route("/api/rooms/:id/projects/:pid", shared(patch(projects::update).delete(projects::remove)))
        // Chỉ phiên đăng nhập của máy này, không mở CORS.
        .route("/api/rooms/local/projects", put(local::put_project))
        .route("/api/rooms/local/group", put(local::put_group))
        .route("/api/rooms/local/issue-threads", get(local_threads::list))
        .route("/api/rooms/local/clone", post(local_clone::create))
        .route("/api/rooms/local/clone/:job", get(local_clone::status).delete(local_clone::cancel))
        .route("/api/rooms/local/workspace", put(local_clone::put_workspace))
        .route("/api/rooms/local/ai-policy", get(ai_policy::get).put(ai_policy::put))
        .route("/api/rooms/local/ai-stop", post(ai_policy::stop))
        .route("/api/rooms/local/plans", get(ai_plan::list))
        .route("/api/rooms/local/pings/:mid/continue", post(ai_plan::resume))
        .route("/api/rooms/local/pings/:mid/discard", post(ai_plan::discard))
        .route("/api/notifications", get(notifications::list))
        .route("/api/notifications/read", post(notifications::read))
        .route("/api/rooms/:id/members/:mid", shared(delete(members::revoke)))
        .route("/ws/rooms/:id", get(ws::upgrade))
        .merge(work::routes())
        .merge(crate::rooms::peer_runtime::routes())
}
