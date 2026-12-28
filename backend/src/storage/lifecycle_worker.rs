//! Worker nền dọn phiên quá hạn. Mặc định chỉ ghi log; xóa thật khi `CASCADE_LIFECYCLE_DELETE=1`.
//! Chỉ xét phiên có dòng trong `native_session_lifecycle`; phiên đóng băng không bao giờ bị chạm.
use super::lifecycle_claim::{claim, due_at, threads_of};
use super::{delete, inventory, protect, Conversation};
use crate::auth::unix_now;
use crate::db::lifecycle_repo;
use crate::error::AppError;
use crate::state::AppState;
use std::time::Duration;
use tokio::time::{interval_at, Instant, MissedTickBehavior};

pub const MAX_BATCH: usize = 20;

#[derive(Debug)]
pub struct Handled {
    pub cli: String,
    pub native_id: String,
    /// `would_delete` | `deleted` | `failed` | `protected_oracle`.
    pub outcome: &'static str,
}

pub fn dry_run() -> bool {
    std::env::var("CASCADE_LIFECYCLE_DELETE").map_or(true, |v| v != "1")
}

pub fn spawn(st: AppState) {
    tokio::spawn(async move {
        let mut tick = interval_at(Instant::now() + Duration::from_secs(120), Duration::from_secs(30 * 60));
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tick.tick().await;
            if let Err(e) = run_round(&st, dry_run()).await {
                tracing::warn!("lifecycle: vòng dọn phiên lỗi: {e}");
            }
        }
    });
}

/// Một vòng quét, cũ nhất trước. Mục bị giữ lại không tính vào `MAX_BATCH` để không chặn mục sau.
pub async fn run_round(st: &AppState, dry_run: bool) -> Result<Vec<Handled>, AppError> {
    let now = unix_now();
    let rows = st.db.run(lifecycle_repo::all).await?;
    let mut due: Vec<_> = rows.into_iter().filter_map(|(key, row)| due_at(&row, now).map(|at| (at, key, row))).collect();
    if due.is_empty() {
        return Ok(Vec::new());
    }
    due.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    let found = inventory::collect(&st.db, &st.config).await?;
    let mut out = Vec::new();
    for (_, (cli, id), row) in due {
        if out.iter().filter(|h: &&Handled| h.outcome != "protected_oracle").count() >= MAX_BATCH {
            break;
        }
        let mut matches = found.iter().filter(|c| c.cli == cli && c.native_id == id);
        let outcome = match (matches.next(), matches.next()) {
            (Some(c), None) => handle(st, c, row.thread_id, now, dry_run).await,
            // Sập sau khi xóa tệp nhưng trước khi ghi `deleted`.
            (None, _) if !dry_run && row.state == "deleting" && matches!(inventory::on_disk(&st.config, &cli, &id), Ok(false)) => {
                let (c, i) = (cli.clone(), id.clone());
                st.db.run(move |conn| lifecycle_repo::set_state(conn, &c, &i, "deleted")).await.map(|()| Some("deleted"))
            }
            _ => Ok(None),
        };
        match outcome {
            Ok(Some(outcome)) => out.push(Handled { cli, native_id: id, outcome }),
            Ok(None) => {}
            Err(e) => tracing::warn!("lifecycle: bỏ qua {cli}:{id}: {e}"),
        }
    }
    Ok(out)
}

/// `None` = giữ lại (bận, ghim, chưa tới hạn).
async fn handle(st: &AppState, c: &Conversation, owner: Option<String>, now: i64, dry_run: bool) -> Result<Option<&'static str>, AppError> {
    let (cli, id) = (c.cli.clone(), c.native_id.clone());
    let (a, b) = (cli.clone(), id.clone());
    let threads = st.db.run(move |conn| threads_of(conn, &a, &b)).await?;
    // Giữ khóa tới hết hàm; thread đang bận thì `acquire` lỗi và mục này để vòng sau.
    let _tickets = threads.iter().map(|t| st.rollovers.acquire(t)).collect::<Result<Vec<_>, _>>()?;
    if matches!(c.lock, Some("running" | "unknown" | "pinned" | "recent")) {
        return Ok(None);
    }
    let (cfg, conv) = (st.config.clone(), c.clone());
    let guard = st.db.run(move |conn| {
        protect::check_conversation(&conv, conv.thread_title.as_deref(), None)?;
        protect::check_linked(conn, &cfg, &conv)?;
        owner.map_or(Ok(()), |t| protect::check_thread(conn, &cfg, &t))
    }).await;
    match guard {
        Err(AppError::Conflict(why)) => {
            tracing::warn!("lifecycle: không dọn {cli}:{id}: {why}");
            return Ok(Some("protected_oracle"));
        }
        other => other?,
    }
    let (a, b) = (cli.clone(), id.clone());
    if !st.db.run(move |conn| claim(conn, &a, &b, &threads, now, !dry_run)).await? {
        return Ok(None);
    }
    if dry_run {
        tracing::info!("lifecycle dry-run: dự kiến dọn {cli}:{id} ({} byte)", c.bytes);
        return Ok(Some("would_delete"));
    }
    if let Err(e) = delete::remove(&st.config, c).await {
        tracing::warn!("lifecycle: chưa xóa được {cli}:{id}, sẽ thử lại: {e}");
        return Ok(Some("failed"));
    }
    tracing::info!("lifecycle: đã dọn {cli}:{id} ({} byte)", c.bytes);
    st.db.run(move |conn| lifecycle_repo::set_state(conn, &cli, &id, "deleted")).await?;
    Ok(Some("deleted"))
}
