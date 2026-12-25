//! Máy Member: kéo hàng đợi của Host về, duyệt tay rồi chạy tại chỗ. Kèm việc nền dọn lease của Host.
mod approve;
mod auto;
mod config;
pub mod http;
pub mod poller;
pub mod store;
mod watch;

use crate::api::rooms::work::{publish_issue, publish_run};
use crate::auth::unix_now;
use crate::db::rooms::work::peer::expire_stale_leases;
use crate::state::AppState;
use axum::routing::{get, post};
use axum::Router;
use std::time::Duration;

const POLL_EVERY: Duration = Duration::from_secs(12);
const SWEEP_EVERY: Duration = Duration::from_secs(30);

/// API cục bộ: chỉ phiên đăng nhập của máy này, không mở CORS.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/rooms/peer/inbox", get(approve::inbox))
        .route("/api/rooms/peer/inbox/:run_id/approve", post(approve::approve))
        .route("/api/rooms/peer/inbox/:run_id/dismiss", post(approve::dismiss))
        .route("/api/rooms/peer/agents/:joined_id/:agent_id", get(config::get).put(config::put))
}

pub fn spawn(st: AppState) {
    let poll = st.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(POLL_EVERY);
        loop {
            tick.tick().await;
            if let Err(e) = poller::poll_once(&poll).await {
                tracing::warn!("Không kéo được hàng đợi phòng nhóm: {e}");
            }
        }
    });
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(SWEEP_EVERY);
        loop {
            tick.tick().await;
            match st.db.run(|c| expire_stale_leases(c, unix_now())).await {
                Ok(expired) => for (run, issue) in expired {
                    publish_run(&st, &run);
                    publish_issue(&st, &issue);
                },
                Err(e) => tracing::warn!("Không dọn được lease quá hạn: {e}"),
            }
        }
    });
}
