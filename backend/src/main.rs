//! OmniChat server entrypoint binding Axum on port 8098 with graceful shutdown.

use omnichat_server::api::build_router;
use omnichat_server::config::AppConfig;
use omnichat_server::db::Db;
use omnichat_server::state::AppState;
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
    let addr = SocketAddr::from(([0, 0, 0, 0], cfg.port));
    let app = build_router(AppState::new(cfg, db));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            tracing::error!("Bind {addr} error: {e}");
            std::process::exit(1);
        }
    };
    tracing::info!("OmniChat server listening on http://{addr}");
    if let Err(e) = axum::serve(listener, app).with_graceful_shutdown(shutdown_signal()).await {
        tracing::error!("Server error: {e}");
    }
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}
