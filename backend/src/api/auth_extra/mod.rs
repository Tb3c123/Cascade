//! Passkey, mã khôi phục và liên kết GitHub/Google (tùy chọn), bổ sung cho `auth_routes`.

mod github;
mod google;
mod identity;
mod me;
mod passkey_login;
mod passkeys;
mod recovery;
mod security;

use crate::state::AppState;
use axum::routing::{delete, get, post, put};
use axum::Router;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/auth/me", get(me::me))
        .route("/api/auth/recovery/regenerate", post(recovery::regenerate))
        .route("/api/auth/recovery/reset", post(recovery::reset))
        .route("/api/auth/passkeys", get(passkeys::list))
        .route("/api/auth/passkeys/:id", delete(passkeys::remove))
        .route("/api/auth/passkeys/register/start", post(passkeys::register_start))
        .route("/api/auth/passkeys/register/finish", post(passkeys::register_finish))
        .route("/api/auth/passkeys/login/start", post(passkey_login::start))
        .route("/api/auth/passkeys/login/finish", post(passkey_login::finish))
        .route("/api/auth/security", get(security::overview))
        .route("/api/auth/oauth/config", put(security::put_config))
        .route("/api/auth/linked/:provider", delete(security::unlink))
        .route("/api/auth/github/device/start", post(github::start))
        .route("/api/auth/github/device/poll", post(github::poll))
        .route("/api/auth/google/start", get(google::start))
        .route("/api/auth/google/callback", get(google::callback))
}
