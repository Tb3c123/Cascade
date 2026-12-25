//! Inbox và trang báo cáo đã lưu.
use super::super::peer::Peer;
use crate::db::rooms::work::{artifacts, inbox as store};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Value};

const CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; script-src 'unsafe-inline'; sandbox allow-scripts";

pub async fn inbox(State(st): State<AppState>, Peer(me): Peer) -> Result<Json<Value>, AppError> {
    let items = st.db.run(move |c| store::items(c, &me.room_id)).await?;
    Ok(Json(json!({ "items": items })))
}

pub async fn artifact(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, art_id)): Path<(String, String)>,
) -> Result<Response, AppError> {
    let html = st.db.run(move |c| artifacts::html(c, &me.room_id, &art_id)).await?;
    let headers = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CONTENT_SECURITY_POLICY, CSP),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::CACHE_CONTROL, "private, max-age=300"),
    ];
    Ok((headers, html).into_response())
}
