//! Cascade server entrypoint binding Axum on port 8098 with graceful shutdown.

use cascade_server::api::build_router;
use cascade_server::config::AppConfig;
use cascade_server::db::{cli_session_repo, Db};
use cascade_server::state::AppState;
use cascade_server::welcome;
use std::net::SocketAddr;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let cfg = match AppConfig::from_env() {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("Config error: {e}");
            std::process::exit(1);
        }
    };
    let db = match Db::open(&cfg.db_path) {
        Ok(d) => d,
        Err(e) => {
            tracing::error!("SQLite init error: {e}");
            std::process::exit(1);
        }
    };
    match db.run(cli_session_repo::fail_interrupted_runs).await {
        Ok(0) => {}
        Ok(n) => tracing::warn!("Đánh dấu {n} lượt chat bị ngắt do khởi động lại"),
        Err(e) => tracing::error!("Không dọn được lượt chat dở: {e}"),
    }
    if let Some(intro) = std::env::var("CASCADE_WELCOME_FILE").ok().and_then(|p| std::fs::read_to_string(p).ok()) {
        let root = cfg.workspace_root.clone();
        if let Err(e) = db.run(move |conn| welcome::seed(conn, &root, &intro)).await {
            tracing::error!("Không tạo được chat giới thiệu: {e}");
        }
    }
    let addr = SocketAddr::from(([0, 0, 0, 0], cfg.port));
    let app = build_router(AppState::new(cfg, db));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            tracing::error!("Bind {addr} error: {e}");
            std::process::exit(1);
        }
    };
    tracing::info!("Cascade server listening on http://{addr}");
    if let Err(e) = axum::serve(listener, app).with_graceful_shutdown(shutdown_signal()).await {
        tracing::error!("Server error: {e}");
    }
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}
