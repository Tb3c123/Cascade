//! API chia sẻ báo cáo HTML 48h (0 mật khẩu) + endpoint công khai `/r/:token` chống DDoS.
mod guard;
mod pack;
mod repo;
mod seal;
pub(crate) use pack::pack;
pub(crate) use repo::sanitize_html;

use crate::auth::middleware::AuthSession;
use crate::auth::unix_now;
use crate::error::AppError;
use crate::state::AppState;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;
use std::sync::Arc;

#[derive(Deserialize)]
pub struct CreateReq {
    pub title: String,
    pub source_path: String,
    /// Bỏ trống thì máy chủ tự đóng gói từ `source_path`.
    #[serde(default)]
    pub html: Option<String>,
    pub workspace_id: Option<String>,
}

#[derive(Deserialize)]
pub struct ListQuery {
    pub source_path: Option<String>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/shares", get(list).post(create).delete(revoke_all))
        .route("/api/shares/:id", delete(revoke))
        .route("/r/:token", get(view_public))
}

async fn create(State(st): State<AppState>, AuthSession(_): AuthSession, Json(req): Json<CreateReq>) -> Result<Json<Value>, AppError> {
    let html = match req.html.filter(|h| !h.trim().is_empty()) {
        Some(h) => h,
        None => pack::pack_from_disk(&st, &req.source_path, req.workspace_id.as_deref()).await?,
    };
    if html.trim().is_empty() {
        return Err(AppError::BadRequest("Nội dung báo cáo trống.".into()));
    }
    let title = if req.title.trim().is_empty() { "Báo cáo Cascade".into() } else { req.title };
    let dir = st.config.data_dir.clone();
    let key = st.config.master_key;
    let item = st.db.run(move |c| repo::create(c, &dir, &key, &title, &req.source_path, &html, unix_now())).await?;
    let url = item.url.clone();
    Ok(Json(json!({ "item": item, "url": url })))
}

async fn list(State(st): State<AppState>, AuthSession(_): AuthSession, Query(q): Query<ListQuery>) -> Result<Json<Value>, AppError> {
    let key = st.config.master_key;
    let items = st.db.run(move |c| repo::list_active(c, &key, q.source_path.as_deref(), unix_now())).await?;
    Ok(Json(json!({ "items": items })))
}

async fn revoke(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Result<Json<Value>, AppError> {
    guard::evict_id(&id);
    let dir = st.config.data_dir.clone();
    let ok = st.db.run(move |c| repo::revoke(c, &dir, &id)).await?;
    Ok(Json(json!({ "ok": ok })))
}

async fn revoke_all(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    let dir = st.config.data_dir.clone();
    let count = st.db.run(move |c| repo::revoke_all(c, &dir)).await?;
    // Xóa cache sau khi DB đã cập nhật để lượt xem xen giữa không nạp lại bản cũ.
    guard::evict_all();
    Ok(Json(json!({ "ok": true, "revoked": count })))
}

fn rate_limited() -> Response {
    (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, "60")], "Quá nhiều lượt truy cập, thử lại sau 60 giây.").into_response()
}

fn serve_bytes(headers: &HeaderMap, etag: &str, body: &[u8]) -> Response {
    if headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) == Some(etag) {
        return StatusCode::NOT_MODIFIED.into_response();
    }
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::ETAG, etag)
        .header(header::CACHE_CONTROL, "private, max-age=300")
        .header("X-Robots-Tag", "noindex, nofollow")
        .header("X-Frame-Options", "DENY")
        .header("Content-Security-Policy", "sandbox allow-scripts; default-src 'none'; style-src 'unsafe-inline'; img-src data:; script-src 'unsafe-inline'")
        .body(Body::from(body.to_vec()))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn view_public(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>) -> Result<Response, AppError> {
    let now = unix_now();
    if !guard::allow_ip(&guard::client_ip(&headers), now) {
        return Ok(rate_limited());
    }
    let thash = repo::hash_token(&token);
    if !guard::allow_share(&thash, now) {
        return Ok(rate_limited());
    }
    if let Some(cached) = guard::get_cached(&thash, now) {
        return Ok(serve_bytes(&headers, &cached.etag, &cached.body));
    }
    let th = thash.clone();
    let found = st.db.run(move |c| repo::find_valid(c, &th, now)).await?;
    let Some((id, expires_at, expired)) = found else {
        return Ok((StatusCode::NOT_FOUND, "Liên kết không tồn tại.").into_response());
    };
    if expired {
        return Ok((StatusCode::GONE, "Liên kết chia sẻ đã hết hạn hoặc bị thu hồi.").into_response());
    }
    let path = repo::snapshot_path(&st.config.data_dir, &id);
    let bytes = tokio::task::spawn_blocking(move || fs::read(&path)).await
        .map_err(|e| AppError::Internal(format!("read share join: {e}")))?
        .map_err(|_| AppError::NotFound("Không tìm thấy bản lưu báo cáo.".into()))?;
    let etag = format!("\"{id}\"");
    let body = Arc::new(bytes);
    guard::put_cached(thash, guard::CachedShare { id, expires_at, etag: etag.clone(), body: Arc::clone(&body) });
    Ok(serve_bytes(&headers, &etag, &body))
}
