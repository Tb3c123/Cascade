//! Read-only workspace file preview & raw image endpoints (path-confined).
use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::state::AppState;
use crate::workspace::{file_reader, raw_image};
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;

const RAW_CACHE: &str = "private, max-age=60, must-revalidate";
/// HTML chạy trong sandbox không có `allow-same-origin`, nên không chạm được phiên đăng nhập.
const HTML_CSP: &str = "sandbox allow-scripts; default-src 'none'; img-src data: blob:; style-src 'unsafe-inline'; script-src 'unsafe-inline'";
/// SVG không có script: sandbox không `allow-scripts`, nên mở trực tiếp không chạy mã cùng origin.
const SVG_CSP: &str = "sandbox; default-src 'none'; style-src 'unsafe-inline'";

#[derive(Debug, Deserialize)]
pub struct FileQuery {
    pub path: String,
    pub workspace_id: Option<String>,
}

/// Run synchronous filesystem work off the async worker threads.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, AppError> + Send + 'static) -> Result<T, AppError> {
    tokio::task::spawn_blocking(f).await.map_err(|e| AppError::Internal(format!("file task: {e}")))?
}

fn etag_matches(headers: &HeaderMap, etag: &str) -> bool {
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(str::trim)
        .any(|t| t == "*" || t.strip_prefix("W/").unwrap_or(t) == etag)
}

pub async fn read_file(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<FileQuery>,
) -> Result<Json<file_reader::FilePreview>, AppError> {
    let linked = st.db.run(crate::storage::linked_ws::list).await?;
    let preview = blocking(move || {
        file_reader::read_file_preview_with_linked(&st.config, &linked, &q.path, q.workspace_id.as_deref())
    })
    .await?;
    Ok(Json(preview))
}

pub async fn read_raw(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<FileQuery>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let linked = st.db.run(crate::storage::linked_ws::list).await?;
    blocking(move || {
        let img = raw_image::stat_raw_image(&st.config, &linked, &q.path, q.workspace_id.as_deref())?;
        let cache = [(header::ETAG, img.etag.clone()), (header::CACHE_CONTROL, RAW_CACHE.to_string())];
        let mut res = if etag_matches(&headers, &img.etag) {
            (StatusCode::NOT_MODIFIED, cache).into_response()
        } else {
            let bytes = img.read()?;
            (cache, [(header::CONTENT_TYPE, img.content_type)], bytes).into_response()
        };
        if img.content_type == raw_image::HTML_TYPE {
            res.headers_mut().insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(HTML_CSP));
            res.headers_mut().insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
        } else if img.content_type == "image/svg+xml" {
            res.headers_mut().insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(SVG_CSP));
            res.headers_mut().insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
        }
        Ok(res)
    })
    .await
}
