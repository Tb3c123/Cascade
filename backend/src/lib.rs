//! Cascade library root exposing router, config, database, auth, and discovery.

pub mod api;
pub mod auth;
pub mod cli_auth;
pub mod config;
pub mod db;
pub mod error;
pub mod factory;
pub mod history;
pub mod kit;
pub mod mcp;
pub mod orchestrator;
pub mod plugins;
pub mod quota;
pub mod roles;
pub mod rooms;
pub mod runner;
pub mod scheduler;
pub mod session;
pub mod skills;
pub mod state;
pub mod storage;
pub mod terminal;
pub mod welcome;
pub mod workspace;
pub mod worktree;

use crate::api::build_router;
use crate::config::{is_local_desktop, AppConfig};
use crate::db::{cli_session_repo, Db};
use crate::error::AppError;
use crate::state::AppState;
use std::net::SocketAddr;

pub async fn serve(
    cfg: AppConfig,
    ready_port: Option<tokio::sync::oneshot::Sender<u16>>,
) -> Result<(), AppError> {
    let db = Db::open(&cfg.db_path)?;
    if let Err(e) = mcp::env_enc::migrate_plaintext_envs(&cfg) {
        tracing::error!("Không mã hóa được env trong mcp.json: {e}");
    }
    plugins::store::cleanup(&cfg);
    auth::recovery::apply_reset_flag(&cfg.data_dir, &db).await;
    match db.run(cli_session_repo::fail_interrupted_runs).await {
        Ok(0) => {}
        Ok(n) => tracing::warn!("Đánh dấu {n} lượt chat bị ngắt do khởi động lại"),
        Err(e) => tracing::error!("Không dọn được lượt chat dở: {e}"),
    }
    match db.run(db::worker_cleanup::cleanup_stuck_workers).await {
        Ok(0) => {}
        Ok(n) => tracing::warn!("Đóng thẻ worker bị kẹt trong {n} tin nhắn"),
        Err(e) => tracing::error!("Không dọn được thẻ worker bị kẹt: {e}"),
    }
    if let Err(e) = db.run(factory::repo::interrupt_running).await {
        tracing::error!("Không dọn được bước Factory dở: {e}");
    }
    if let Err(e) = db.run(worktree::state::fail_interrupted).await {
        tracing::error!("Không dọn được nhánh riêng tạo dở: {e}");
    }
    if let Err(e) = db.run(db::worker_cleanup::reset_working_seats).await {
        tracing::error!("Không dọn được ghế Bàn tròn bị kẹt: {e}");
    }
    if let Err(e) = db.run(db::rooms::work::runs::fail_interrupted).await {
        tracing::error!("Không dọn được lượt Agent dở: {e}");
    }
    if let Some(intro) = std::env::var("CASCADE_WELCOME_FILE").ok().and_then(|p| std::fs::read_to_string(p).ok()) {
        let root = cfg.workspace_root.clone();
        if let Err(e) = db.run(move |conn| welcome::seed(conn, &root, &intro)).await {
            tracing::error!("Không tạo được chat giới thiệu: {e}");
        }
    }
    rooms::clone::job::cleanup_leftovers(&cfg.workspace_root);
    let ip = if is_local_desktop() { [127, 0, 0, 1] } else { [0, 0, 0, 0] };
    let addr = SocketAddr::from((ip, cfg.port));
    let state = AppState::new(cfg, db);
    crate::workspace::models::spawn_refresher(state.models.clone(), state.config.clone());
    crate::kit::auto::spawn_updater(state.clone());
    crate::history::backfill::spawn(state.db.clone());
    crate::storage::maintenance::spawn(state.db.clone(), (*state.config).clone());
    crate::storage::lifecycle_worker::spawn(state.clone());
    crate::scheduler::worker::spawn_scheduler(state.clone());
    crate::rooms::peer_runtime::spawn(state.clone());
    let clones = state.clones.clone();
    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| AppError::Internal(format!("Bind {addr} error: {e}")))?;
    let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(addr.port());
    if let Some(tx) = ready_port {
        let _ = tx.send(actual_port);
    }
    tracing::info!("Cascade server listening on http://{}:{actual_port}", addr.ip());
    let served = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await;
    clones.stop_all().await;
    served.map_err(|e| AppError::Internal(format!("Server error: {e}")))
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}
