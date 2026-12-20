//! Multipart upload & authenticated download for Thread attachments (<= 10 MiB).

use crate::auth::middleware::AuthSession;
use crate::auth::{random_hex, unix_now};
use crate::db::settings_repo::{self, AttachmentRow};
use crate::db::thread_repo;
use crate::error::AppError;
use crate::state::AppState;
use axum::body::Body;
use axum::extract::{Multipart, Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use axum::Json;
use std::fs;

const MAX_BYTES: usize = 10 * 1024 * 1024;

pub async fn upload(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<AttachmentRow>), AppError> {
    let mut thread_id: Option<String> = None;
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut filename = String::from("upload.bin");
    let mut media_type = String::from("application/octet-stream");

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("multipart lỗi: {e}")))?
    {
        match field.name() {
            Some("thread_id") => {
                let txt = field
                    .text()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("thread_id lỗi: {e}")))?;
                thread_id = Some(txt.trim().to_string());
            }
            Some("file") => {
                if let Some(name) = field.file_name() {
                    filename = sanitize_filename(name);
                }
                if let Some(ct) = field.content_type() {
                    media_type = ct.to_string();
                }
                let data = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("đọc tệp lỗi: {e}")))?;
                if data.is_empty() {
                    return Err(AppError::BadRequest("Tệp rỗng.".into()));
                }
                if data.len() > MAX_BYTES {
                    return Err(AppError::PayloadTooLarge("Tệp vượt quá 10 MiB.".into()));
                }
                file_bytes = Some(data.to_vec());
            }
            _ => {}
        }
    }

    let tid = thread_id.ok_or_else(|| AppError::BadRequest("Thiếu thread_id.".into()))?;
    let bytes = file_bytes.ok_or_else(|| AppError::BadRequest("Thiếu file.".into()))?;
    let check_tid = tid.clone();
    let exists = st
        .db
        .run(move |conn| Ok(thread_repo::get_thread(conn, &check_tid)?.is_some()))
        .await?;
    if !exists {
        return Err(AppError::NotFound("Không tìm thấy Thread.".into()));
    }

    let att_dir = st.config.attachments_dir();
    fs::create_dir_all(&att_dir)
        .map_err(|e| AppError::Internal(format!("create attachments dir: {e}")))?;
    let key = random_hex::<16>()?;
    fs::write(att_dir.join(&key), &bytes)
        .map_err(|e| AppError::Internal(format!("write attachment: {e}")))?;

    let row = AttachmentRow {
        id: format!("att_{}", random_hex::<8>()?),
        thread_id: tid,
        message_seq: None,
        storage_key: key,
        filename,
        media_type,
        size_bytes: bytes.len() as i64,
        created_at: unix_now(),
    };
    let to_save = row.clone();
    st.db
        .run(move |conn| settings_repo::insert_attachment(conn, &to_save))
        .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

pub async fn download(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
) -> Result<Response, AppError> {
    let row = st
        .db
        .run(move |conn| settings_repo::get_attachment(conn, &id))
        .await?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy tệp đính kèm.".into()))?;
    let bytes = fs::read(st.config.attachments_dir().join(&row.storage_key))
        .map_err(|_| AppError::NotFound("Tệp không còn trên đĩa.".into()))?;
    let mut resp = Response::new(Body::from(bytes));
    *resp.status_mut() = StatusCode::OK;
    if let Ok(ct) = HeaderValue::from_str(&row.media_type) {
        resp.headers_mut().insert(header::CONTENT_TYPE, ct);
    }
    let disp = format!("attachment; filename=\"{}\"", row.filename.replace('"', ""));
    if let Ok(cd) = HeaderValue::from_str(&disp) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, cd);
    }
    Ok(resp)
}

fn sanitize_filename(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if clean.is_empty() {
        "upload.bin".to_string()
    } else {
        clean.chars().take(80).collect()
    }
}

/// Tệp đã gắn vào tin nhắn của thread, theo số thứ tự tin: để lịch sử chat hiện lại ảnh.
pub fn by_message(conn: &rusqlite::Connection, thread_id: &str) -> Result<serde_json::Map<String, serde_json::Value>, AppError> {
    let err = |e: rusqlite::Error| AppError::Internal(format!("attachments by message: {e}"));
    let mut stmt = conn.prepare("SELECT message_seq, id, filename, media_type FROM attachments
        WHERE thread_id = ?1 AND message_seq IS NOT NULL ORDER BY created_at").map_err(err)?;
    let mut out = serde_json::Map::new();
    let rows = stmt.query_map([thread_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?))).map_err(err)?;
    for row in rows {
        let (seq, id, filename, media_type) = row.map_err(err)?;
        let list = out.entry(seq.to_string()).or_insert_with(|| serde_json::json!([]));
        if let Some(a) = list.as_array_mut() { a.push(serde_json::json!({ "id": id, "filename": filename, "media_type": media_type })); }
    }
    Ok(out)
}
