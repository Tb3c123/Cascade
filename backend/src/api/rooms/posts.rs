//! Tạo kênh và gửi tin nhắn, rồi phát cho mọi máy đang nối.
use super::input::{link, new_id, optional, required, Input};
use super::peer::Peer;
use crate::auth::unix_now;
use crate::db::rooms::{self, messages, Channel, Message};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct ChannelReq {
    name: String,
}

#[derive(Deserialize)]
pub struct MessageReq {
    channel_id: String,
    body: String,
    report_url: Option<String>,
    branch: Option<String>,
}

pub async fn channel(
    State(st): State<AppState>,
    Peer(me): Peer,
    Input(req): Input<ChannelReq>,
) -> Result<(StatusCode, Json<Channel>), AppError> {
    let channel = Channel {
        id: new_id("ch")?,
        room_id: me.room_id,
        name: required(&req.name, "Tên kênh", 80)?,
        created_at: unix_now(),
    };
    let row = channel.clone();
    st.db.run(move |c| rooms::insert_channel(c, &row)).await?;
    st.rooms.publish(&channel.room_id, json!({ "type": "channel_created", "channel": channel }));
    Ok((StatusCode::CREATED, Json(channel)))
}

pub async fn message(
    State(st): State<AppState>,
    Peer(me): Peer,
    Input(req): Input<MessageReq>,
) -> Result<(StatusCode, Json<Message>), AppError> {
    let message = Message {
        id: new_id("msg")?,
        room_id: me.room_id,
        channel_id: req.channel_id,
        member_id: me.id,
        sender_name: me.display_name,
        device_label: me.device_label,
        body: required(&req.body, "Nội dung tin nhắn", 20_000)?,
        report_url: link(req.report_url.as_deref().unwrap_or(""))?,
        branch: optional(req.branch.as_deref().unwrap_or(""), "Tên nhánh", 200)?,
        created_at: unix_now(),
        issue_id: String::new(),
        kind: "chat".into(),
    };
    let row = message.clone();
    st.db.run(move |c| messages::insert(c, &row)).await?;
    st.rooms.publish(&message.room_id, json!({ "type": "message_created", "message": message }));
    Ok((StatusCode::CREATED, Json(message)))
}
