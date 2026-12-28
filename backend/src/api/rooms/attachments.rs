//! Ảnh đính kèm của Teams Chat: tải lên byte thô (chỉ PNG/JPEG/WebP) và tải về có xác thực Peer.
use super::input::new_id;
use super::peer::Peer;
use crate::auth::unix_now;
use crate::db::rooms::attachments::{self, Attachment};
use crate::db::rooms::AttachmentMeta;
use crate::error::AppError;
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use std::path::PathBuf;

pub const MAX_IMAGE: usize = 5 * 1024 * 1024;
const MAX_ROOM: i64 = 200 * 1024 * 1024;
const ORPHAN_TTL: i64 = 24 * 3600;

pub(super) fn room_dir(st: &AppState, room_id: &str) -> PathBuf {
    st.config.data_dir.join("room_attachments").join(room_id)
}

/// Nhận diện theo magic bytes, không tin tên tệp hay `Content-Type` máy gửi.
fn sniff(b: &[u8]) -> Option<(&'static str, &'static str)> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("image/png", "png"))
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpg"))
    } else if b.len() >= 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else {
        None
    }
}

fn too_large() -> AppError {
    AppError::PayloadTooLarge("Mỗi ảnh tối đa 5 MB.".into())
}

fn io(e: std::io::Error) -> AppError {
    AppError::Internal(format!("lưu ảnh: {e}"))
}

/// Ghi dòng tạm (kèm dọn mồ côi và kiểm hạn mức trong cùng một lượt khóa kho).
async fn reserve(st: &AppState, row: Attachment) -> Result<(), AppError> {
    let (stale, saved) = st
        .db
        .run(move |c| {
            let stale = attachments::purge_orphans(c, row.created_at - ORPHAN_TTL)?;
            let saved = if attachments::room_bytes(c, &row.room_id)? + row.size_bytes > MAX_ROOM {
                Err(AppError::PayloadTooLarge("Phòng đã dùng hết 200 MB dung lượng ảnh.".into()))
            } else {
                attachments::insert(c, &row)
            };
            Ok((stale, saved))
        })
        .await?;
    for (room_id, file_key) in stale {
        if let Err(e) = tokio::fs::remove_file(room_dir(st, &room_id).join(file_key)).await {
            tracing::debug!("Không xóa được ảnh mồ côi: {e}");
        }
    }
    saved
}

pub async fn upload(
    State(st): State<AppState>,
    Peer(me): Peer,
    body: Result<Bytes, BytesRejection>,
) -> Result<(StatusCode, Json<AttachmentMeta>), AppError> {
    let bytes = body.map_err(|e| match e.status() {
        StatusCode::PAYLOAD_TOO_LARGE => too_large(),
        _ => AppError::BadRequest("Không đọc được dữ liệu ảnh.".into()),
    })?;
    if bytes.len() > MAX_IMAGE {
        return Err(too_large());
    }
    let (media_type, ext) = sniff(&bytes).ok_or_else(|| AppError::BadRequest("Chỉ nhận ảnh PNG, JPEG hoặc WebP.".into()))?;
    let id = new_id("att")?;
    let file_key = format!("{id}.{ext}");
    let meta = AttachmentMeta { id: id.clone(), media_type: media_type.into(), size_bytes: bytes.len() as i64 };
    let room_id = me.room_id;
    reserve(&st, Attachment {
        id: id.clone(), room_id: room_id.clone(), member_id: me.id, media_type: meta.media_type.clone(),
        size_bytes: meta.size_bytes, file_key: file_key.clone(), created_at: unix_now(),
    })
    .await?;
    let dir = room_dir(&st, &room_id);
    let written = async {
        tokio::fs::create_dir_all(&dir).await?;
        tokio::fs::write(dir.join(&file_key), &bytes).await
    }
    .await;
    // Ghi lỗi, hoặc phòng bị xóa giữa chừng: không để lại dòng hay tệp mồ côi.
    let (rid, aid) = (room_id.clone(), id.clone());
    let kept = st.db.run(move |c| attachments::find(c, &rid, &aid)).await?.is_some();
    if let Err(e) = written {
        st.db.run(move |c| attachments::delete(c, &room_id, &id)).await?;
        return Err(io(e));
    }
    if !kept {
        let _ = tokio::fs::remove_dir_all(&dir).await;
        return Err(AppError::NotFound("Phòng không còn tồn tại.".into()));
    }
    Ok((StatusCode::CREATED, Json(meta)))
}

pub async fn download(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, id)): Path<(String, String)>,
) -> Result<impl IntoResponse, AppError> {
    let missing = || AppError::NotFound("Không tìm thấy ảnh trong phòng này.".into());
    let room_id = me.room_id.clone();
    let (file_key, media_type) = st.db.run(move |c| attachments::find(c, &room_id, &id)).await?.ok_or_else(missing)?;
    let bytes = tokio::fs::read(room_dir(&st, &me.room_id).join(file_key)).await.map_err(|_| missing())?;
    let headers = [
        (header::CONTENT_TYPE, media_type),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        (header::CONTENT_DISPOSITION, "inline".to_string()),
        (header::CONTENT_SECURITY_POLICY, "default-src 'none'; sandbox".to_string()),
        (header::CACHE_CONTROL, "private, max-age=86400, immutable".to_string()),
    ];
    Ok((headers, bytes))
}
