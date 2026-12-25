//! Bình luận của từng Issue (lưu chung bảng tin nhắn, `issue_id` khác rỗng).
use super::super::input::{link, new_id, optional, required, Input};
use super::super::peer::Peer;
use crate::auth::unix_now;
use crate::db::rooms::{self, messages, work, Message};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct CommentReq {
    body: String,
    branch: Option<String>,
    report_url: Option<String>,
}

pub async fn list(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, issue_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    let out = st
        .db
        .run(move |c| {
            work::get(c, &me.room_id, &issue_id)?;
            Ok(json!({ "comments": messages::comments(c, &me.room_id, &issue_id)? }))
        })
        .await?;
    Ok(Json(out))
}

pub async fn create(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, issue_id)): Path<(String, String)>,
    Input(req): Input<CommentReq>,
) -> Result<(StatusCode, Json<Message>), AppError> {
    let mut comment = Message {
        id: new_id("msg")?,
        room_id: me.room_id,
        channel_id: String::new(),
        member_id: me.id,
        sender_name: me.display_name,
        device_label: me.device_label,
        body: required(&req.body, "Nội dung bình luận", 20_000)?,
        report_url: link(req.report_url.as_deref().unwrap_or(""))?,
        branch: optional(req.branch.as_deref().unwrap_or(""), "Tên nhánh", 200)?,
        created_at: unix_now(),
        issue_id,
        kind: "comment".into(),
    };
    let comment = st
        .db
        .run(move |c| {
            work::get(c, &comment.room_id, &comment.issue_id)?;
            comment.channel_id = rooms::list_channels(c, &comment.room_id)?
                .into_iter()
                .next()
                .ok_or_else(|| AppError::NotFound("Phòng chưa có kênh nào.".into()))?
                .id;
            messages::insert(c, &comment)?;
            Ok(comment)
        })
        .await?;
    let event = json!({ "type": "comment_created", "issue_id": comment.issue_id, "comment": comment });
    st.rooms.publish(&comment.room_id, event);
    Ok((StatusCode::CREATED, Json(comment)))
}
