//! Host cấu hình Git Target của phòng.
use super::input::{optional, Input};
use super::peer::Peer;
use crate::db::rooms::{self, Room};
use crate::error::AppError;
use crate::rooms::git_target::{clean_url, local_origin, valid_branch};
use crate::state::AppState;
use axum::extract::State;
use axum::Json;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct GitReq {
    git_repo_url: Option<String>,
    git_base_branch: Option<String>,
    git_push_mode: Option<String>,
}

/// Dò `origin` khi tạo phòng; không phải kho git thì để trống.
pub(super) async fn detect_origin(st: &AppState, workspace_id: Option<&str>) -> String {
    local_origin(st, workspace_id).await
}

fn apply(room: &mut Room, req: GitReq) -> Result<(), AppError> {
    if let Some(v) = req.git_repo_url {
        let v = optional(&v, "Địa chỉ kho Git", 500)?;
        room.git_repo_url = if v.is_empty() {
            v
        } else {
            clean_url(&v).ok_or_else(|| AppError::BadRequest("Địa chỉ kho Git phải là https://, ssh:// hoặc git@máy:kho.".into()))?
        };
    }
    if let Some(v) = req.git_base_branch {
        let v = v.trim().to_string();
        if !valid_branch(&v) {
            return Err(AppError::BadRequest("Tên nhánh gốc không hợp lệ.".into()));
        }
        room.git_base_branch = v;
    }
    if let Some(v) = req.git_push_mode {
        if !["branch", "pr", "local"].contains(&v.as_str()) {
            return Err(AppError::BadRequest("Chế độ push phải là branch, pr hoặc local.".into()));
        }
        room.git_push_mode = v;
    }
    Ok(())
}

pub async fn update(State(st): State<AppState>, Peer(me): Peer, Input(req): Input<GitReq>) -> Result<Json<Room>, AppError> {
    me.host_only()?;
    let room = st
        .db
        .run(move |c| {
            let mut room = rooms::get_room(c, &me.room_id)?;
            apply(&mut room, req)?;
            rooms::set_git(c, &room.id, &room.git_repo_url, &room.git_base_branch, &room.git_push_mode)?;
            Ok(room)
        })
        .await?;
    // Sự kiện đi tới cả Member nên không kèm mã mời.
    let mut public = room.clone();
    public.invite_code = None;
    st.rooms.publish(&room.id, json!({ "type": "room_updated", "room": public }));
    Ok(Json(room))
}
