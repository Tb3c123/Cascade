//! `@mention` trong bình luận đánh thức Agent.
use super::dispatch::dispatch;
use crate::db::rooms::work::agents;
use crate::db::rooms::{Member, Message};
use crate::state::AppState;

const MAX_MENTIONS: usize = 2;

/// Trả mã các lượt vừa tạo. Bình luận đã lưu nên lỗi của một Agent chỉ ghi log, không làm hỏng yêu cầu.
/// Member chỉ đánh thức được Agent của chính mình: nội dung bình luận đi thẳng vào lời giao việc,
/// nên chỉ Host mới được đưa nó tới máy của người khác.
pub(super) async fn wake(st: &AppState, me: &Member, comment: &Message, mut ids: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    ids.retain(|id| !id.is_empty() && seen.insert(id.clone()));
    ids.truncate(MAX_MENTIONS);
    let mut out = Vec::new();
    for agent_id in ids {
        let (room, aid) = (comment.room_id.clone(), agent_id.clone());
        let Ok(agent) = st.db.run(move |c| agents::get(c, &room, &aid)).await else { continue };
        if me.role != "host" && agent.owner_member_id != me.id {
            continue;
        }
        // Issue đã có lượt chờ hoặc đang chạy thì `dispatch` từ chối, không tạo trùng.
        match dispatch(st, &comment.room_id, &comment.issue_id, &agent_id, &me.id, &comment.body).await {
            Ok(run) => out.push(run.id),
            Err(e) => tracing::debug!("Không đánh thức được Agent {agent_id}: {e}"),
        }
    }
    out
}
