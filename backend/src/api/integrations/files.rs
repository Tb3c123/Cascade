//! Read-only workspace file preview & raw image endpoints (path-confined).
use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::state::AppState;
use crate::workspace::file_reader;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct FileQuery {
    pub path: String,
    pub workspace_id: Option<String>,
}

pub async fn read_file(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<FileQuery>,
) -> Result<Json<file_reader::FilePreview>, AppError> {
    let preview = file_reader::read_file_preview(&st.config, &q.path, q.workspace_id.as_deref())?;
    Ok(Json(preview))
}

pub async fn read_raw(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<FileQuery>,
) -> Result<Response, AppError> {
    let (content_type, bytes) = file_reader::read_raw_image(&st.config, &q.path, q.workspace_id.as_deref())?;
    Ok(([(header::CONTENT_TYPE, content_type)], bytes).into_response())
}
