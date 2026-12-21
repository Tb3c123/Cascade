//! Cascade server entrypoint binding Axum on port 8098 with graceful shutdown.

use cascade_server::config::AppConfig;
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
    if let Err(e) = cascade_server::serve(cfg, None).await {
        tracing::error!("{e}");
        std::process::exit(1);
    }
}
