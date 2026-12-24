//! Quota thật của các CLI có ghế trong Bàn tròn, đọc từ ảnh chụp trong DB (không gọi mạng).
use super::CrewMember;
use crate::db::usage_repo;
use crate::error::AppError;
use crate::orchestrator::settings::load_settings;
use crate::quota::CliQuotaView;
use rusqlite::Connection;
use serde::Serialize;

/// Ảnh chụp cũ hơn mức này thì coi là số cũ.
const STALE_SECS: i64 = 30 * 60;

#[derive(Serialize)]
pub struct CrewCliQuota {
    pub cli: String,
    pub h5_used_pct: Option<f64>,
    pub week_used_pct: Option<f64>,
    pub h5_reset_at: Option<String>,
    pub week_reset_at: Option<String>,
    pub stale: bool,
    pub cooldown_until: Option<i64>,
    pub plan_type: Option<String>,
    /// Cửa sổ 5h hoặc tuần đã chạm `quota_rotate_pct`.
    pub over_threshold: bool,
}

/// Mỗi CLI một dòng, theo thứ tự ghế. CLI chưa đo được thì % là null và `stale = true`.
pub(super) fn for_members(conn: &Connection, members: &[CrewMember], now: i64) -> Result<Vec<CrewCliQuota>, AppError> {
    let limit = f64::from(load_settings(conn)?.quota_rotate_pct);
    let rows = usage_repo::get_quota_snapshots(conn)?;
    let mut out: Vec<CrewCliQuota> = Vec::new();
    for m in members {
        if out.iter().any(|q| q.cli == m.cli) {
            continue;
        }
        let row = rows.iter().find(|r| r.cli == m.cli);
        let view = row.and_then(|r| r.payload_json.as_deref())
            .and_then(|raw| serde_json::from_str::<CliQuotaView>(raw).ok());
        let fresh = view.as_ref().is_some_and(|v| !v.stale)
            && row.and_then(|r| r.observed_at).is_some_and(|at| now - at <= STALE_SECS);
        let v = view.unwrap_or_else(|| CliQuotaView::unknown(&m.cli));
        out.push(CrewCliQuota {
            cli: m.cli.clone(),
            over_threshold: [v.h5_used_pct, v.week_used_pct].into_iter().flatten().any(|p| p >= limit),
            h5_used_pct: v.h5_used_pct,
            week_used_pct: v.week_used_pct,
            h5_reset_at: v.h5_reset_at,
            week_reset_at: v.week_reset_at,
            stale: !fresh,
            // Cột riêng mới là số đúng; bản trong payload là lúc chụp.
            cooldown_until: row.and_then(|r| r.cooldown_until).filter(|&u| u > now),
            plan_type: v.plan_type,
        });
    }
    Ok(out)
}
