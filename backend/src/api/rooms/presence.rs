//! Presence thật: máy còn gửi nhịp tim thì còn sẵn sàng, đóng tab trình duyệt không bị coi là offline.
use super::input::Input;
use super::peer::Peer;
use crate::auth::unix_now;
use crate::db::rooms::{members, Member};
use crate::error::AppError;
use crate::rooms::auto::Policy;
use crate::state::AppState;
use axum::extract::State;
use axum::Json;
use serde::Deserialize;
use serde_json::json;

const STALE_AFTER: i64 = 60;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct PresenceReq {
    presence: Option<String>,
    ai_mode: Option<String>,
}

/// `connected` = đang mở WebSocket. Chỉ cứu Host và máy 0.41 (chưa từng gửi nhịp tim).
fn display(m: &Member, connected: bool, now: i64) -> String {
    let fresh = m.runtime_seen_at.is_some_and(|at| now - at <= STALE_AFTER);
    let local = connected && (m.role == "host" || m.runtime_seen_at.is_none());
    if fresh || local { m.presence.clone() } else { "offline".into() }
}

pub(super) fn fill(list: &mut [Member], online: &[String]) {
    let now = unix_now();
    for m in list {
        m.status = display(m, online.contains(&m.id), now);
    }
}

/// Không dùng lại sự kiện `presence` (đang mang danh sách máy đang nối WebSocket).
fn announce(st: &AppState, member: &mut Member) {
    let online = st.rooms.online(&member.room_id);
    fill(std::slice::from_mut(member), &online);
    st.rooms.publish(&member.room_id, json!({ "type": "member_updated", "member": member }));
}

/// Chỉ sửa chính người gọi; thân `{}` là nhịp tim thuần.
pub async fn update(State(st): State<AppState>, Peer(me): Peer, Input(req): Input<PresenceReq>) -> Result<Json<Member>, AppError> {
    if req.presence.as_deref().is_some_and(|p| !["online", "away", "busy"].contains(&p)) {
        return Err(AppError::BadRequest("Trạng thái chỉ nhận online, away hoặc busy.".into()));
    }
    if req.ai_mode.as_deref().is_some_and(|m| !["manual", "away_plan", "paused"].contains(&m)) {
        return Err(AppError::BadRequest("Chế độ AI chỉ nhận manual, away_plan hoặc paused.".into()));
    }
    let mut member = st
        .db
        .run(move |c| members::set_presence(c, &me.id, req.presence.as_deref(), req.ai_mode.as_deref(), unix_now()))
        .await?;
    announce(&st, &mut member);
    Ok(Json(member))
}

pub(crate) async fn sync_hosts(st: &AppState, p: &Policy) -> Result<(), AppError> {
    let (presence, mode) = (p.presence.clone(), p.ai_mode());
    for mut host in st.db.run(move |c| members::set_host_presence(c, &presence, mode, unix_now())).await? {
        announce(st, &mut host);
    }
    Ok(())
}

/// Nhịp tim của các phòng máy này làm Host.
pub(crate) async fn host_heartbeat(st: &AppState) -> Result<(), AppError> {
    for mut host in st.db.run(|c| members::touch_hosts(c, unix_now())).await? {
        announce(st, &mut host);
    }
    Ok(())
}
