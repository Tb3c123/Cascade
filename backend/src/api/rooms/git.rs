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
pub(super) struct GitReq {
    git_repo_url: Option<String>,
    git_base_branch: Option<String>,
    git_push_mode: Option<String>,
}

/// Dò `origin` khi tạo phòng; không phải kho git thì để trống.
pub(super) async fn detect_origin(st: &AppState, workspace_id: Option<&str>) -> String {
    local_origin(st, workspace_id).await
}

/// Làm sạch và áp các trường Git được gửi lên; dùng cho Git của phòng lẫn của từng dự án.
pub(super) fn apply_git(req: GitReq, url: &mut String, base: &mut String, mode: &mut String) -> Result<(), AppError> {
    if let Some(v) = req.git_repo_url {
        let v = optional(&v, "Địa chỉ kho Git", 500)?;
        *url = if v.is_empty() {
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
        *base = v;
    }
    if let Some(v) = req.git_push_mode {
        if !["branch", "pr", "local"].contains(&v.as_str()) {
            return Err(AppError::BadRequest("Chế độ push phải là branch, pr hoặc local.".into()));
        }
        *mode = v;
    }
    Ok(())
}

pub async fn update(State(st): State<AppState>, Peer(me): Peer, Input(req): Input<GitReq>) -> Result<Json<Room>, AppError> {
    me.host_only()?;
    let room = st
        .db
        .run(move |c| {
            let mut room = rooms::get_room(c, &me.room_id)?;
            apply_git(req, &mut room.git_repo_url, &mut room.git_base_branch, &mut room.git_push_mode)?;
            rooms::set_git(c, &room.id, &room.git_repo_url, &room.git_base_branch, &room.git_push_mode)?;
            Ok(room)
        })
        .await?;
    // Sự kiện đi tới cả Member nên không kèm mã mời và thư mục của Host. Bỏ hẳn khóa `workspace_id`
    // (không gửi null) để giao diện Host khi gộp sự kiện không mất giá trị đang có.
    let mut public = json!(room);
    if let Some(fields) = public.as_object_mut() {
        fields.remove("invite_code");
        fields.remove("workspace_id");
    }
    st.rooms.publish(&room.id, json!({ "type": "room_updated", "room": public }));
    Ok(Json(room))
}
