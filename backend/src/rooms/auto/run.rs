//! Lượt tự động khi đi vắng, chung cho Host và Member: quét ping còn chờ, quyết định và giữ chỗ.
use super::source::{self, Source};
use super::{decide, exec, ledger, policy, store, DecideCtx, Decision, Key};
use crate::api::rooms::work::launch::is_repo;
use crate::auth::unix_now;
use crate::db::rooms::{err, JoinedRoom};
use crate::error::AppError;
use crate::rooms::peer_runtime::ping_store::PeerPing;
use crate::state::AppState;
use rusqlite::{params, Connection};

/// Quét ở nền; gọi thừa vô hại vì giữ chỗ là nguyên tử.
pub fn kick(st: &AppState) {
    let st = st.clone();
    tokio::spawn(async move {
        if let Err(e) = sweep(&st).await {
            tracing::warn!("Lượt tự động: {e}");
        }
    });
}

/// Member vừa kéo tin: nhớ phòng có đang dừng AI không; đang dừng thì hủy ngay lượt của phòng đó.
pub(crate) async fn sync_halt(st: &AppState, room: &JoinedRoom, at: Option<i64>) -> Result<(), AppError> {
    let (id, host, rid) = (room.id.clone(), room.host_url.clone(), room.room_id.clone());
    let running = st.db.run(move |c| {
        c.execute("UPDATE team_joined_rooms SET ai_halted_at = ?2 WHERE id = ?1", params![id, at]).map_err(err)?;
        if at.is_none() { return Ok(Vec::new()); }
        ledger::stop_running(c, Some((&host, &rid)), unix_now())
    }).await?;
    for (thread_id, run_id) in running {
        st.runs.stop(&thread_id, &run_id);
    }
    if at.is_some() { kick(st); }
    Ok(())
}

async fn sweep(st: &AppState) -> Result<(), AppError> {
    for ping in st.db.run(store::candidates).await? {
        let p = ping.clone();
        let (armed, halted) = st.db.run(move |c| Ok((policy::load(c)?.armed(), store::halted(c, &p)?))).await?;
        if halted {
            st.db.run(move |c| skip(c, &ping)).await?;
        } else if armed {
            if let Err(e) = attempt(st, ping).await {
                tracing::debug!("Chưa tự chạy được ping: {e}");
            }
        }
    }
    Ok(())
}

/// Ghi sổ `skipped`: tin này không bao giờ tự chạy (phòng đang dừng AI, tin trước lúc bật).
fn skip(c: &Connection, p: &PeerPing) -> Result<(), AppError> {
    let now = unix_now();
    if ledger::try_claim_once(c, Key::of(p), &p.channel_id, &p.sender_member_id, now)? {
        ledger::finish(c, Key::of(p), "skipped", "", "", "", now)?;
    }
    Ok(())
}

/// `decide()` và giữ chỗ trong cùng một `db.run`.
fn claim(c: &Connection, p: &PeerPing, room_halted: bool) -> Result<Decision, AppError> {
    let now = unix_now();
    let policy = policy::load(c)?;
    let decision = decide(DecideCtx {
        policy: &policy,
        room_ai_halted: room_halted || store::halted(c, p)?,
        msg_seq: p.seq,
        msg_at: p.created_at,
        room_mark: policy::room_mark(c, &p.host_url, &p.room_id)?,
        already_tried: ledger::tried(c, Key::of(p))?,
        has_running: ledger::has_running(c)?,
        count_24h: ledger::count_24h(c, now)?,
        chain_count: ledger::count_chain(c, &p.host_url, &p.room_id, &p.channel_id, &p.sender_member_id, now)?,
        soft_confirmed: false,
    });
    match decision {
        // Mốc chỉ tiến, nên tin cũ ghi sổ luôn để không kéo lại mỗi vòng.
        Decision::Skip("before_enabled") => skip(c, p)?,
        Decision::Skip("paused") if !policy.paused => skip(c, p)?,
        Decision::HoldLimit(_) | Decision::HoldSoftLimit => {
            // Giữ chỗ trước để không đè lên lượt chạy tay vừa bắt đầu.
            if !store::take(c, p)? { return Ok(Decision::Skip("busy")); }
            store::set_state(c, p, "acked", "limit")?;
        }
        Decision::RunAwayPlan => {
            if !store::take(c, p)? || !ledger::try_claim_once(c, Key::of(p), &p.channel_id, &p.sender_member_id, now)? {
                return Ok(Decision::Skip("busy"));
            }
        }
        _ => {}
    }
    Ok(decision)
}

async fn claude_resting(st: &AppState) -> bool {
    let quotas = st.quota.get_all(&st.db, &st.config, false).await.unwrap_or_default();
    quotas.iter().any(|q| q.cli == "claude" && q.cooldown_until.is_some_and(|u| u > unix_now()))
}

async fn attempt(st: &AppState, ping: PeerPing) -> Result<(), AppError> {
    // Hết quota thì nằm chờ, chưa ghi sổ nên vòng sau thử lại.
    if claude_resting(st).await { return Ok(()); }
    let Some(src): Option<Source> = source::load(st, &ping).await? else { return Ok(()) };
    // Bắt buộc kho git để chạy trong worktree riêng; chưa có thì để duyệt tay.
    if !is_repo(st, src.workspace_id.as_deref()).await? { return Ok(()); }
    let (p, halted) = (ping.clone(), src.halted);
    match st.db.run(move |c| claim(c, &p, halted)).await? {
        Decision::RunAwayPlan => {
            source::announce(st, &ping, "working", "").await;
            tokio::spawn(exec::run(st.clone(), ping, src));
        }
        Decision::HoldLimit(_) | Decision::HoldSoftLimit => source::announce(st, &ping, "acked", "limit").await,
        _ => {}
    }
    Ok(())
}
