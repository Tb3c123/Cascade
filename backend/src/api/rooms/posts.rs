//! Tạo kênh và gửi tin nhắn (kèm `@ping`/rep), rồi phát cho mọi máy đang nối.
use super::input::{link, new_id, optional, required, Input};
use super::peer::Peer;
use crate::auth::unix_now;
use crate::db::rooms::{self, members, messages, Channel, Member, Message};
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

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct MessageReq {
    /// Rỗng thì vào kênh đầu tiên của phòng.
    pub channel_id: String,
    pub body: String,
    pub report_url: Option<String>,
    pub branch: Option<String>,
    pub target_member_id: Option<String>,
    pub reply_to_id: Option<String>,
    pub commit_sha: Option<String>,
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

/// Ghi một tin chat chung; dùng cho cả REST và tin báo kết quả do Host tự gửi.
pub(super) async fn post(st: &AppState, me: Member, req: MessageReq) -> Result<Message, AppError> {
    let target = optional(req.target_member_id.as_deref().unwrap_or(""), "Máy được ping", 64)?;
    let mut message = Message {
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
        kind: "chat".into(),
        ping_status: if target.is_empty() { String::new() } else { "sent".into() },
        target_member_id: target,
        reply_to_id: optional(req.reply_to_id.as_deref().unwrap_or(""), "Tin được trả lời", 64)?,
        commit_sha: optional(req.commit_sha.as_deref().unwrap_or(""), "Mã commit", 64)?,
        ..Message::default()
    };
    let (message, original) = st
        .db
        .run(move |c| {
            if !message.target_member_id.is_empty()
                && !members::list_for(c, &message.room_id)?.iter().any(|m| m.id == message.target_member_id)
            {
                return Err(AppError::BadRequest("Máy được ping không còn trong phòng.".into()));
            }
            if message.channel_id.is_empty() {
                message.channel_id = rooms::list_channels(c, &message.room_id)?.first().map(|ch| ch.id.clone()).unwrap_or_default();
            }
            messages::insert(c, &mut message)?;
            let answered = !message.reply_to_id.is_empty()
                && messages::set_ping_status(c, &message.room_id, &message.reply_to_id, "replied")?;
            let original = answered.then(|| messages::get(c, &message.room_id, &message.reply_to_id)).transpose()?;
            Ok((message, original))
        })
        .await?;
    st.rooms.publish(&message.room_id, json!({ "type": "message_created", "message": message }));
    if let Some(original) = original {
        st.rooms.publish(&message.room_id, json!({ "type": "message_updated", "message": original }));
    }
    Ok(message)
}

pub async fn message(
    State(st): State<AppState>,
    Peer(me): Peer,
    Input(req): Input<MessageReq>,
) -> Result<(StatusCode, Json<Message>), AppError> {
    Ok((StatusCode::CREATED, Json(post(&st, me, req).await?)))
}
