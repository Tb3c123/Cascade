//! Chốt một lượt tự động: sổ cái, `hold`, kế hoạch giữ riêng, chuỗi lỗi và chuông.
use super::{ledger, policy, store, Key};
use crate::auth::unix_now;
use crate::db::rooms::notifications;
use crate::error::AppError;
use crate::rooms::peer_runtime::ping_store::PeerPing;
use crate::state::AppState;

pub(super) enum End {
    Ready { hash: String, head: String },
    Failed { why: String, quota: bool },
    Stopped,
}

/// Chốt sổ, ghi `hold`, đếm lỗi và báo chuông. Trả `(hold, chính sách vừa bị tự tạm dừng)`.
pub(super) async fn close(st: &AppState, p: &PeerPing, thread_id: String, end: End) -> Result<(&'static str, Option<super::Policy>), AppError> {
    let p = p.clone();
    st.db.run(move |c| {
        let now = unix_now();
        let (state, hash, why) = match &end {
            End::Ready { hash, .. } => ("plan_ready", hash.as_str(), ""),
            End::Failed { why, .. } => ("failed", "", why.as_str()),
            End::Stopped => ("stopped", "", ""),
        };
        // `false` = Kill Switch đã chốt trước: bỏ kế hoạch.
        let live = ledger::finish(c, Key::of(&p), state, &thread_id, hash, why, now)?;
        let mut hold = "stopped";
        let mut paused = None;
        match &end {
            End::Ready { hash, head } if live => {
                hold = "plan_ready";
                store::set_state(c, &p, "acked", hold)?;
                store::save_plan(c, &p.msg_id, &thread_id, hash, head)?;
                policy::record_fail_streak(c, false, false, now)?;
                notifications::auto_plan(c, &thread_id, &p.msg_id, false, &p.room_name)?;
            }
            End::Failed { why, quota } => {
                if *quota { hold = "limit"; }
                store::set_state(c, &p, "acked", hold)?;
                let next = policy::record_fail_streak(c, *quota, true, now)?;
                paused = Some(next).filter(|n| n.paused);
                notifications::auto_plan(c, &thread_id, &p.msg_id, true, why)?;
            }
            _ => store::set_state(c, &p, "acked", hold)?,
        }
        Ok((hold, paused))
    })
    .await
}
