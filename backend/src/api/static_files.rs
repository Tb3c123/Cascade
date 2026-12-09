//! Static frontend assets and SPA navigation fallback with canonical path checks.
use crate::state::AppState;
use axum::extract::State;
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;
use std::fs;
use std::path::{Component, Path};

pub async fn serve_spa(State(st): State<AppState>, uri: Uri) -> Response {
    if uri.path().starts_with("/api/") {
        return (StatusCode::NOT_FOUND, Json(json!({"error": {
            "code": "not_found", "message": "Không tìm thấy endpoint."
        }}))).into_response();
    }
    let Some(root) = st.config.static_dir.clone() else {
        return (StatusCode::NOT_FOUND,
            "Frontend chưa được cấu hình (OMNICHAT_STATIC_DIR).").into_response();
    };
    // File operations run outside the async worker pool.
    tokio::task::spawn_blocking(move || serve_file(&root, uri.path()))
        .await.unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn serve_file(root: &Path, request: &str) -> Response {
    let Ok(canon_root) = fs::canonicalize(root) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let clean = request.trim_start_matches('/');
    if Path::new(clean).components().any(|c| matches!(c, Component::ParentDir)) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let clean = if clean.is_empty() { "index.html" } else { clean };
    let mut path = canon_root.join(clean);
    let mut cache = if clean.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else { "no-cache" };
    if !path.is_file() {
        if Path::new(clean).extension().is_some() && clean != "index.html" {
            return StatusCode::NOT_FOUND.into_response();
        }
        path = canon_root.join("index.html");
        cache = "no-cache";
    }
    let Ok(resolved) = fs::canonicalize(&path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !resolved.starts_with(&canon_root) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mime = match path.extension().and_then(|v| v.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "json" => "application/json",
        "webmanifest" => "application/manifest+json",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    };
    match fs::read(resolved) {
        Ok(bytes) => ([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, cache)], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

#[test]
fn static_assets_and_path_boundaries() {
    let root = std::env::temp_dir().join(format!("omnichat-static-{}", std::process::id()));
    let assets = root.join("assets");
    fs::create_dir_all(&assets).unwrap();
    fs::write(root.join("index.html"), "SPA").unwrap();
    fs::write(assets.join("app.js"), "js").unwrap();
    let response = serve_file(&root, "/assets/app.js");
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/javascript; charset=utf-8");
    assert_eq!(response.headers()[header::CACHE_CONTROL], "public, max-age=31536000, immutable");
    for path in ["/../secret", "/missing.js"] {
        assert_eq!(serve_file(&root, path).status(), StatusCode::NOT_FOUND);
    }
    #[cfg(unix)] {
        std::os::unix::fs::symlink("/etc/hostname", assets.join("escape.txt")).unwrap();
        assert_eq!(serve_file(&root, "/assets/escape.txt").status(), StatusCode::NOT_FOUND);
        fs::remove_file(root.join("index.html")).unwrap();
        std::os::unix::fs::symlink("/etc/hostname", root.join("index.html")).unwrap();
        assert_eq!(serve_file(&root, "/navigation").status(), StatusCode::NOT_FOUND);
    }
    fs::remove_dir_all(root).unwrap();
}
