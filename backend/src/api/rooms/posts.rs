//! Gửi tin nhắn (kèm `@ping`/rep), rồi phát cho mọi máy đang nối.
use super::input::{link, new_id, optional, required, Input};
use super::peer::Peer;
use crate::auth::unix_now;
use crate::db::rooms::{attachments, channels, members, messages, notifications, Member, Message};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::json;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct MessageReq {
    pub body: String,
    /// Kênh muốn gửi vào; rep thì theo kênh của tin gốc.
    pub channel_id: Option<String>,
    pub report_url: Option<String>,
    pub branch: Option<String>,
    pub target_member_id: Option<String>,
    pub reply_to_id: Option<String>,
    /// Đích của `@ping`: `human` (nhắn người) hoặc `ai` (giao AI làm).
    pub target_kind: Option<String>,
    /// `ai` = tin do AI gửi; chỉ để hiển thị, không cấp quyền.
    pub kind: Option<String>,
    pub commit_sha: Option<String>,
    /// Ảnh đã tải lên qua `POST .../attachments`, tối đa 4.
    pub attachment_ids: Option<Vec<String>>,
}

fn kinds(req: &MessageReq) -> Result<(String, String), AppError> {
    let kind = match req.kind.as_deref().unwrap_or("") {
        "" | "chat" => "chat",
        "ai" => "ai",
        _ => return Err(AppError::BadRequest("Loại tin chỉ nhận rỗng hoặc ai.".into())),
    };
    let target = req.target_kind.as_deref().unwrap_or("");
    if !["", "human", "ai"].contains(&target) {
        return Err(AppError::BadRequest("Đích ping chỉ nhận human hoặc ai.".into()));
    }
    Ok((kind.into(), target.into()))
}

/// Máy Host báo chuông tin của máy khác.
fn notify_host(c: &rusqlite::Connection, m: &Message) -> Result<(), AppError> {
    let Some(host) = members::find_host(c, &m.room_id)? else { return Ok(()) };
    let channel = channels::list_for(c, &m.room_id)?.into_iter().find(|x| x.id == m.channel_id);
    notifications::chat(c, notifications::Chat {
        channel_name: channel.map(|x| x.name).unwrap_or_default(),
        host_url: String::new(), room_id: m.room_id.clone(), channel_id: m.channel_id.clone(),
        message_id: m.id.clone(), sender_name: m.sender_name.clone(), body: m.body.clone(), from_ai: m.kind == "ai",
        pings_me: m.target_member_id == host.id, replies_me: m.reply_to_member_id == host.id,
    })
}

/// Ghi một tin chat chung; dùng cho cả REST và tin báo kết quả do Host tự gửi.
pub(super) async fn post(st: &AppState, me: Member, req: MessageReq) -> Result<Message, AppError> {
    let target = optional(req.target_member_id.as_deref().unwrap_or(""), "Máy được ping", 64)?;
    let (kind, target_kind) = kinds(&req)?;
    let from_peer = me.role != "host";
    let images = req.attachment_ids.unwrap_or_default();
    if images.len() > 4 {
        return Err(AppError::BadRequest("Mỗi tin tối đa 4 ảnh.".into()));
    }
    // Tin chỉ có ảnh được để trống chữ; `@ping` thì vẫn phải nói rõ việc cần làm.
    let text = if images.is_empty() || !target.is_empty() { required } else { optional };
    let mut message = Message {
        id: new_id("msg")?,
        room_id: me.room_id,
        channel_id: req.channel_id.unwrap_or_default(),
        member_id: me.id,
        sender_name: me.display_name,
        device_label: me.device_label,
        body: text(&req.body, "Nội dung tin nhắn", 20_000)?,
        report_url: link(req.report_url.as_deref().unwrap_or(""))?,
        branch: optional(req.branch.as_deref().unwrap_or(""), "Tên nhánh", 200)?,
        created_at: unix_now(),
        kind,
        target_kind: if target.is_empty() { String::new() } else { target_kind },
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
            message.channel_id = channels::resolve(c, &message.room_id, &message.channel_id, &message.reply_to_id)?;
            let failed = |e: rusqlite::Error| AppError::Internal(format!("gửi tin: {e}"));
            let tx = c.unchecked_transaction().map_err(failed)?;
            messages::insert(&tx, &mut message)?;
            attachments::bind(&tx, &message.room_id, &message.member_id, &message.id, &images)?;
            let room_id = message.room_id.clone();
            attachments::fill(&tx, &room_id, std::slice::from_mut(&mut message))?;
            let answered = !message.reply_to_id.is_empty()
                && messages::set_ping_status(&tx, &message.room_id, &message.reply_to_id, "replied")?;
            let original = answered.then(|| messages::get(&tx, &message.room_id, &message.reply_to_id)).transpose()?;
            tx.commit().map_err(failed)?;
            // Chuông hỏng không được làm hỏng việc gửi tin.
            if from_peer {
                if let Err(e) = notify_host(c, &message) {
                    tracing::warn!("Không ghi được thông báo: {e}");
                }
            }
            Ok((message, original))
        })
        .await?;
    st.rooms.publish(&message.room_id, json!({ "type": "message_created", "message": message }));
    if let Some(original) = original {
        st.rooms.publish(&message.room_id, json!({ "type": "message_updated", "message": original }));
    }
    if !message.target_member_id.is_empty() {
        crate::rooms::auto::run::kick(st);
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
