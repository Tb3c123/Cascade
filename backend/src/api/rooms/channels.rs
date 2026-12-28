//! Host tạo, đổi tên và lưu trữ kênh chat. Không xóa kênh để giữ tin nhắn và bình luận Issue.
use super::input::{new_id, optional, required, Input};
use super::peer::Peer;
use crate::auth::unix_now;
use crate::db::rooms::{channels, Channel};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct CreateReq {
    name: String,
    description: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateReq {
    name: Option<String>,
    description: Option<String>,
    archived: Option<bool>,
}

fn name_of(value: &str) -> Result<String, AppError> {
    required(value, "Tên kênh", 80)
}

fn description_of(value: &str) -> Result<String, AppError> {
    optional(value, "Mô tả kênh", 200)
}

pub async fn create(
    State(st): State<AppState>,
    Peer(me): Peer,
    Input(req): Input<CreateReq>,
) -> Result<(StatusCode, Json<Channel>), AppError> {
    me.host_only()?;
    let channel = Channel {
        id: new_id("ch")?,
        room_id: me.room_id,
        name: name_of(&req.name)?,
        description: description_of(req.description.as_deref().unwrap_or(""))?,
        created_at: unix_now(),
        archived_at: None,
    };
    let row = channel.clone();
    st.db.run(move |c| channels::insert(c, &row)).await?;
    st.rooms.publish(&channel.room_id, json!({ "type": "channel_created", "channel": channel }));
    Ok((StatusCode::CREATED, Json(channel)))
}

pub async fn update(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, channel_id)): Path<(String, String)>,
    Input(req): Input<UpdateReq>,
) -> Result<Json<Channel>, AppError> {
    me.host_only()?;
    let name = req.name.as_deref().map(name_of).transpose()?;
    let description = req.description.as_deref().map(description_of).transpose()?;
    let channel = st
        .db
        .run(move |c| {
            let all = channels::list_for(c, &me.room_id)?;
            let at = all.iter().position(|ch| ch.id == channel_id)
                .ok_or_else(|| AppError::NotFound("Không tìm thấy kênh trong phòng này.".into()))?;
            if at == 0 && req.archived == Some(true) {
                return Err(AppError::Conflict("Không lưu trữ được kênh mặc định của phòng.".into()));
            }
            let mut channel = all[at].clone();
            if let Some(v) = name { channel.name = v; }
            if let Some(v) = description { channel.description = v; }
            if let Some(on) = req.archived {
                channel.archived_at = on.then(|| channel.archived_at.unwrap_or_else(unix_now));
            }
            channels::update(c, &channel)?;
            Ok(channel)
        })
        .await?;
    st.rooms.publish(&channel.room_id, json!({ "type": "channel_updated", "channel": channel }));
    Ok(Json(channel))
}
