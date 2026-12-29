//! Máy Member: kéo hàng đợi của Host về, duyệt tay rồi chạy tại chỗ. Kèm việc nền dọn lease của Host.
mod approve;
mod chat_poll;
mod config;
pub mod http;
pub mod issue_sync;
pub(crate) mod job;
mod ping_launch;
pub(crate) mod ping_store;
mod pings;
pub mod poller;
mod self_claim;
pub mod store;
pub(crate) mod watch;

pub(crate) use pings::{host_status, settle as settle_ping};

use crate::api::rooms::work::{publish_issue, publish_run};
use crate::auth::unix_now;
use crate::db::rooms::work::peer::expire_stale_leases;
use crate::db::rooms::{joined, JoinedRoom};
use crate::error::AppError;
use crate::rooms::auto::ledger;
use crate::state::AppState;
use axum::routing::{get, post};
use axum::Router;
use std::time::Duration;

const POLL_EVERY: Duration = Duration::from_secs(12);
const SWEEP_EVERY: Duration = Duration::from_secs(30);
/// Đồng bộ trạng thái Issue mỗi 25 vòng kéo (khoảng 5 phút).
const SYNC_ROUNDS: u32 = 25;

pub(crate) async fn room_of(st: &AppState, joined_id: &str) -> Result<JoinedRoom, AppError> {
    let id = joined_id.to_string();
    st.db.run(joined::list_all).await?.into_iter().find(|r| r.id == id)
        .ok_or_else(|| AppError::NotFound("Máy này không còn ở trong phòng đó.".into()))
}

async fn pull_loop(st: AppState) {
    let busy = poller::InFlight::default();
    let mut tick = tokio::time::interval(POLL_EVERY);
    loop {
        tick.tick().await;
        if let Err(e) = crate::api::rooms::presence::host_heartbeat(&st).await {
            tracing::warn!("Không ghi được nhịp tim Host: {e}");
        }
        if let Err(e) = poller::spawn_round(&st, &busy).await {
            tracing::warn!("Không kéo được hàng đợi phòng nhóm: {e}");
        }
        // Thử lại ping còn chờ (máy bận, hết quota).
        crate::rooms::auto::run::kick(&st);
    }
}

/// API cục bộ: chỉ phiên đăng nhập của máy này, không mở CORS.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/rooms/peer/inbox", get(approve::inbox))
        .route("/api/rooms/peer/inbox/:run_id/approve", post(approve::approve))
        .route("/api/rooms/peer/inbox/:run_id/dismiss", post(approve::dismiss))
        .route("/api/rooms/peer/agents/:joined_id/:agent_id", get(config::get).put(config::put))
        .route("/api/rooms/peer/pings", get(pings::list))
        .route("/api/rooms/peer/pings/:msg_id/run", post(pings::run))
        .route("/api/rooms/peer/self-claim", post(self_claim::create))
}

pub fn spawn(st: AppState) {
    let poll = st.clone();
    tokio::spawn(async move {
        let mut stale = poll.db.run(ping_store::reset_working).await.unwrap_or_else(|e| {
            tracing::warn!("Không mở lại được ping dang dở: {e}");
            Vec::new()
        });
        // Lượt tự động dang dở đã mất cùng tiến trình: chốt lại, không chạy lại, không chặn lượt mới.
        if let Err(e) = poll.db.run(|c| ledger::stop_running(c, None, unix_now())).await {
            tracing::warn!("Không chốt được lượt tự động dang dở: {e}");
        }
        // Vòng kéo đứng riêng: đồng bộ Issue hay mở lại ping có chờ lâu cũng không làm trễ nhịp tim.
        tokio::spawn(pull_loop(poll.clone()));
        let mut tick = tokio::time::interval(POLL_EVERY);
        let mut round = 0u32;
        loop {
            tick.tick().await;
            if round % SYNC_ROUNDS == 0 {
                if let Err(e) = issue_sync::sync_once(&poll).await {
                    tracing::warn!("Không đồng bộ được trạng thái Issue: {e}");
                }
            }
            round = round.wrapping_add(1);
            pings::release_stale(&poll, &mut stale).await;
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
