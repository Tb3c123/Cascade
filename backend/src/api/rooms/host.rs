//! Host: liệt kê, tạo, xóa phòng và đổi mã mời.
use super::git;
use super::input::{new_id, new_invite, optional, required, Input};
use super::snapshot::{load_snapshot, Snapshot};
use crate::auth::middleware::AuthSession;
use crate::auth::{random_hex, unix_now};
use crate::db::rooms::{self, channels, joined, local, members, Channel, Member, Room};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct CreateReq {
    name: String,
    workspace_id: Option<String>,
    host_name: Option<String>,
    device_label: Option<String>,
    invite_ttl_hours: Option<i64>,
}

#[derive(Deserialize)]
pub struct InviteReq {
    ttl_hours: Option<i64>,
}

fn or_default(value: Option<String>, fallback: &str, label: &str) -> Result<String, AppError> {
    let v = optional(value.as_deref().unwrap_or(""), label, 60)?;
    Ok(if v.is_empty() { fallback.to_string() } else { v })
}

pub async fn list(State(st): State<AppState>, AuthSession(_): AuthSession) -> Result<Json<Value>, AppError> {
    let out = st
        .db
        .run(|c| {
            Ok(json!({
                "hosted": rooms::list_rooms(c)?, "joined": joined::list_all(c)?,
                "groups": local::groups(c)?, "local_projects": local::projects(c)?,
            }))
        })
        .await?;
    Ok(Json(out))
}

pub async fn create(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Input(req): Input<CreateReq>,
) -> Result<(StatusCode, Json<Snapshot>), AppError> {
    let now = unix_now();
    let (code, expires) = new_invite(req.invite_ttl_hours)?;
    let git_repo_url = git::detect_origin(&st, req.workspace_id.as_deref()).await;
    let room = Room {
        id: format!("rm_{}", random_hex::<3>()?),
        name: required(&req.name, "Tên phòng", 80)?,
        workspace_id: req.workspace_id,
        host_name: or_default(req.host_name, "Lead", "Tên chủ phòng")?,
        invite_code: Some(code),
        invite_expires_at: expires,
        created_at: now,
        git_repo_url,
        git_base_branch: "main".into(),
        git_push_mode: "branch".into(),
    };
    let channel = Channel {
        id: new_id("ch")?, room_id: room.id.clone(), name: "# Chung · Phân việc".into(),
        description: String::new(), created_at: now, archived_at: None,
    };
    let host = Member {
        id: new_id("mb")?,
        room_id: room.id.clone(),
        display_name: room.host_name.clone(),
        device_label: or_default(req.device_label, "Máy chủ", "Nhãn máy")?,
        role: "host".into(),
        joined_at: now,
        last_seen_at: now,
        ..Member::default()
    };
    let room_id = room.id.clone();
    st.db
        .run(move |c| {
            let tx = c.unchecked_transaction().map_err(|e| AppError::Internal(format!("tạo phòng: {e}")))?;
            rooms::insert_room(&tx, &room)?;
            channels::insert(&tx, &channel)?;
            members::insert(&tx, &host, None)?;
            tx.commit().map_err(|e| AppError::Internal(format!("tạo phòng: {e}")))
        })
        .await?;
    Ok((StatusCode::CREATED, Json(load_snapshot(&st, room_id, true).await?)))
}

pub async fn remove(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    super::work::runs::stop_room(&st, &id).await?;
    let room_id = id.clone();
    if !st.db.run(move |c| rooms::delete_room(c, &room_id)).await? {
        return Err(AppError::NotFound("Không tìm thấy phòng.".into()));
    }
    st.rooms.close(&id);
    // Dòng ảnh đã mất theo khóa ngoại; dọn nốt tệp trên đĩa.
    if let Err(e) = tokio::fs::remove_dir_all(super::attachments::room_dir(&st, &id)).await {
        if e.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!("Không xóa được thư mục ảnh của phòng: {e}");
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn invite(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path(id): Path<String>,
    Input(req): Input<InviteReq>,
) -> Result<Json<Value>, AppError> {
    let (code, expires) = new_invite(req.ttl_hours)?;
    let saved = code.clone();
    if !st.db.run(move |c| rooms::set_invite(c, &id, &saved, expires)).await? {
        return Err(AppError::NotFound("Không tìm thấy phòng.".into()));
    }
    Ok(Json(json!({ "invite_code": code, "invite_expires_at": expires })))
}
