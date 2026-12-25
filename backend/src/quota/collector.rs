//! Quota collector with 5-minute cache TTL, refresh coalescing, DB persistence & cooldowns.

use crate::auth::unix_now;
use crate::config::AppConfig;
use crate::db::{usage_repo, Db};
use crate::error::AppError;
use crate::quota::{agy_usage, cli_probes, local_logs, CliQuotaView};
use std::collections::HashMap;
use tokio::sync::{Mutex, RwLock};

const QUOTA_TTL_SECS: i64 = 300;
/// Không CLI nào trả số liệu trực tiếp thì thử lại sau chừng này giây, không giữ cache đủ TTL.
const QUOTA_RETRY_SECS: i64 = 30;

#[derive(Default)]
struct CachedQuotas {
    fetched_at: i64,
    items: HashMap<String, CliQuotaView>,
}

pub struct QuotaCollector {
    cache: RwLock<CachedQuotas>,
    refresh_lock: Mutex<()>,
}

impl Default for QuotaCollector { fn default() -> Self { Self::new() } }

impl QuotaCollector {
    pub fn new() -> Self {
        Self { cache: RwLock::new(CachedQuotas::default()), refresh_lock: Mutex::new(()) }
    }

    pub async fn get_all(&self, db: &Db, config: &AppConfig, force: bool) -> Result<Vec<CliQuotaView>, AppError> {
        let now = unix_now();
        if !force {
            let guard = self.cache.read().await;
            if guard.fetched_at > 0 && now - guard.fetched_at < QUOTA_TTL_SECS {
                return Ok(ordered_views(&guard.items, now));
            }
        }
        let _lock = self.refresh_lock.lock().await;
        let now2 = unix_now();
        if !force {
            let guard = self.cache.read().await;
            if guard.fetched_at > 0 && now2 - guard.fetched_at < QUOTA_TTL_SECS {
                return Ok(ordered_views(&guard.items, now2));
            }
        }
        self.refresh_inner(db, config, now2).await
    }

    pub async fn record_cooldown(&self, db: &Db, cli: &str, until: Option<i64>) -> Result<(), AppError> {
        let c = cli.to_string();
        db.run(move |conn| usage_repo::set_cli_cooldown(conn, &c, until)).await?;
        let mut guard = self.cache.write().await;
        if let Some(item) = guard.items.get_mut(cli) {
            item.cooldown_until = until;
        }
        Ok(())
    }

    async fn refresh_inner(&self, db: &Db, config: &AppConfig, now: i64) -> Result<Vec<CliQuotaView>, AppError> {
        let db_rows = db.run(usage_repo::get_quota_snapshots).await?;
        let mut saved: HashMap<String, usage_repo::QuotaSnapshotRow> =
            db_rows.into_iter().map(|r| (r.cli.clone(), r)).collect();
        let (agy, claude_live, codex_live) = tokio::join!(
            agy_usage::probe_agy_quota(&config.agy_bin),
            cli_probes::probe_claude_quota(&config.claude_bin, now),
            cli_probes::probe_codex_quota(&config.codex_bin, now),
        );
        let any_live = [&agy, &claude_live, &codex_live].iter().any(|v| v.as_ref().is_some_and(|v| !v.stale));
        let claude = merge_local(claude_live, local_logs::read_claude_usage(&config.claude_home, now));
        let codex = merge_local(codex_live, local_logs::read_codex_quota(&config.codex_home, now));

        let mut merged = HashMap::new();
        for (cli, live) in [("agy", agy), ("claude", claude), ("codex", codex)] {
            let prev = saved.remove(cli);
            let cooldown = prev.as_ref().and_then(|p| p.cooldown_until).filter(|&u| u > now);
            let mut view = live.unwrap_or_else(|| fallback_from_db(cli, prev));
            view.cooldown_until = cooldown;
            if view.source != "unknown" && !view.stale {
                let (c_name, src) = (cli.to_string(), view.source.clone());
                if let Ok(json) = serde_json::to_string(&view) {
                    let _ = db.run(move |conn| usage_repo::upsert_quota_snapshot(conn, &c_name, now, &src, &json)).await;
                }
            } else if let Ok((_, _, micro)) = db.run({
                let c_name = cli.to_string();
                move |conn| usage_repo::sum_usage_since(conn, &c_name, now - 86_400)
            }).await {
                if micro > 0 && view.cost_day_usd.is_none() {
                    view.cost_day_usd = Some((micro as f64) / 1_000_000.0);
                    view.source = "cascade local usage".into();
                }
            }
            merged.insert(cli.to_string(), view);
        }
        let result = ordered_views(&merged, now);
        let mut guard = self.cache.write().await;
        guard.fetched_at = if any_live { now } else { now - (QUOTA_TTL_SECS - QUOTA_RETRY_SECS) };
        guard.items = merged;
        Ok(result)
    }
}

fn fallback_from_db(cli: &str, prev: Option<usage_repo::QuotaSnapshotRow>) -> CliQuotaView {
    if let Some(row) = prev {
        if let Some(raw) = row.payload_json {
            if let Ok(mut parsed) = serde_json::from_str::<CliQuotaView>(&raw) {
                parsed.stale = true;
                return parsed;
            }
        }
    }
    CliQuotaView::unknown(cli)
}

fn merge_local(live: Option<CliQuotaView>, local: Option<CliQuotaView>) -> Option<CliQuotaView> {
    match (live, local) {
        (Some(mut v), Some(loc)) => {
            v.cost_day_usd = v.cost_day_usd.or(loc.cost_day_usd);
            v.cost_week_usd = v.cost_week_usd.or(loc.cost_week_usd);
            v.tokens_5h = v.tokens_5h.or(loc.tokens_5h);
            Some(v)
        }
        (a, b) => a.or(b),
    }
}

fn ordered_views(map: &HashMap<String, CliQuotaView>, now: i64) -> Vec<CliQuotaView> {
    ["agy", "claude", "codex"]
        .iter()
        .map(|k| {
            let mut v = map.get(*k).cloned().unwrap_or_else(|| CliQuotaView::unknown(k));
            if v.cooldown_until.is_some_and(|u| u <= now) {
                v.cooldown_until = None;
            }
            v
        })
        .collect()
}
