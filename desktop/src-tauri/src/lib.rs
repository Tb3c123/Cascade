//! Tauri v2 desktop host: khởi chạy cascade-server cục bộ và mở WebView cùng origin.

use cascade_server::config::AppConfig;
use std::path::PathBuf;
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;
use tracing_subscriber::EnvFilter;

#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |folder| {
        let _ = tx.send(folder.map(|f| f.to_string()));
    });
    rx.await.ok().flatten()
}

fn configure_env(app: &tauri::App) {
    std::env::set_var("CASCADE_LOCAL_DESKTOP", "1");
    std::env::set_var("CASCADE_PORT", "0");
    if std::env::var_os("CASCADE_DATA_DIR").is_none() {
        if let Ok(dir) = app.path().app_data_dir() {
            std::env::set_var("CASCADE_DATA_DIR", dir);
        }
    }
    if std::env::var_os("CASCADE_WORKSPACE_ROOT").is_none() {
        if let Ok(home) = app.path().home_dir() {
            std::env::set_var("CASCADE_WORKSPACE_ROOT", home.join("Cascade-workspace"));
        }
    }
    if std::env::var_os("CASCADE_STATIC_DIR").is_none() {
        if let Ok(res) = app.path().resource_dir() {
            let bundled = res.join("static");
            if bundled.is_dir() {
                std::env::set_var("CASCADE_STATIC_DIR", bundled);
            }
            let shared = res.join("shared");
            if shared.is_dir() && std::env::var_os("CASCADE_SHARED_DIR").is_none() {
                std::env::set_var("CASCADE_SHARED_DIR", shared);
            }
        }
    }
}

fn start_backend(cfg: AppConfig) -> u16 {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");
        rt.block_on(async move {
            if let Err(e) = cascade_server::serve(cfg, Some(tx)).await {
                tracing::error!("Cascade desktop server error: {e}");
            }
        });
    });
    rx.blocking_recv().expect("cascade-server port")
}

pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .try_init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![pick_folder])
        .setup(|app| {
            configure_env(app);
            let cfg = AppConfig::from_env().map_err(|e| std::io::Error::other(e.to_string()))?;
            let _ = PathBuf::from(&cfg.workspace_root);
            let port = start_backend(cfg);
            let url = format!("http://127.0.0.1:{port}")
                .parse()
                .map_err(std::io::Error::other)?;
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.navigate(url);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Cascade desktop");
}
