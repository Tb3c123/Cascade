//! Auto-claim: tự duyệt mục chờ của Agent đã bật, chỉ Plan/Edit và trong trần lượt 24 giờ.
use super::approve::{approve_peer_run, ApproveReq};
use super::store::{self, PeerInboxItem};
use crate::auth::unix_now;
use crate::db::rooms::work::agents::{self, Local};
use crate::error::AppError;
use crate::state::AppState;
use rusqlite::Connection;

/// Cấu hình phải gắn đúng phòng đã tham gia (mã do máy này sinh): Host khác không mượn được bằng cách gửi trùng `agent_id`.
fn allowed(c: &Connection, item: &PeerInboxItem) -> Result<Option<Local>, AppError> {
    let Some(local) = agents::local_in(c, &item.joined_room_id, &item.agent_id)? else { return Ok(None) };
    let safe = local.auto_claim && !local.workspace_id.is_empty() && matches!(local.execution_mode.as_str(), "plan" | "edit");
    let used = store::count_local_runs_24h(c, &item.agent_id, unix_now() - 86_400)?;
    Ok((safe && used < local.daily_limit).then_some(local))
}

pub(super) async fn claim_pending(st: &AppState) -> Result<(), AppError> {
    for item in st.db.run(store::pending).await? {
        // Đếm lại trước từng mục để một vòng kéo cũng không vượt trần.
        let row = item.clone();
        let Some(local) = st.db.run(move |c| allowed(c, &row)).await? else { continue };
        let req = ApproveReq {
            workspace_id: Some(local.workspace_id), cli: local.cli, tier: Some(local.tier),
            execution_mode: Some(local.execution_mode), content_hash: item.content_hash,
        };
        if let Err(e) = approve_peer_run(st, item.run_id, req).await {
            tracing::warn!("Không tự nhận được việc {}: {e}", item.issue_code);
        }
    }
    Ok(())
}
