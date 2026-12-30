//! Chọn CLI/model/effort cho worker ngầm theo tier, nhóm việc và quota.
use super::delegate::DelegateReq;
use crate::auth::unix_now;
use crate::error::AppError;
use crate::orchestrator::router::{plan_route, RouteCandidate, RouteRequest};
use crate::orchestrator::settings::{load_settings, OrchestratorSettings};
use crate::quota::CliQuotaView;
use crate::roles::{resolve::prefer, RoleItem};
use crate::state::AppState;

const UNSUPPORTED: &str = "Sub-worker chỉ hỗ trợ claude hoặc codex.";

fn plan(settings: &OrchestratorSettings, quotas: &[CliQuotaView], (req, agent_role): (&DelegateReq, &str), cli: &str, model: Option<&str>) -> Vec<RouteCandidate> {
    plan_route(settings, quotas, &RouteRequest {
        cli, model, effort: None, tier: req.tier.as_deref().unwrap_or(""), agent_role,
        auto_failover: true, now: unix_now(), task_group: req.task_group.as_deref(),
    })
}

fn is_worker(c: &RouteCandidate) -> bool {
    matches!(c.cli.as_str(), "claude" | "codex")
}

/// Ghi CLI và model đã chọn vào `req`, trả về effort.
pub(super) async fn resolve(st: &AppState, req: &mut DelegateReq, role: Option<&RoleItem>) -> Result<String, AppError> {
    if !matches!(req.cli.as_str(), "auto" | "claude" | "codex") {
        return Err(AppError::BadRequest(UNSUPPORTED.into()));
    }
    let mut settings = st.db.run(load_settings).await?;
    // Cấu hình tra theo mã vai thật, không theo bí danh người gọi dùng.
    let name = role.map_or_else(|| req.role.clone(), |r| r.id.clone());
    if let Some(role) = role {
        if req.tier.as_deref().is_none_or(str::is_empty) { req.tier = Some(role.def.tier.clone()); }
        // CLI người dùng cấu hình cho vai đứng trước `task_routes`.
        if let Some(cli) = role.pinned_cli().filter(|_| req.cli == "auto") {
            settings = prefer(&settings, &name, req.task_group.as_deref(), cli, &role.def.tier);
        }
    }
    let quotas = st.quota.get_all(&st.db, &st.config, false).await.unwrap_or_default();
    let model = req.model.as_deref().filter(|m| !m.trim().is_empty());
    let mut candidates = plan(&settings, &quotas, (req, &name), &req.cli, model);
    // CLI chọn tay đang cooldown: model đi kèm không dùng được cho CLI khác, chọn lại như `auto`.
    if req.cli != "auto" && candidates.first().is_some_and(|c| c.cli != req.cli) {
        candidates = plan(&settings, &quotas, (req, &name), "auto", None);
    }
    if req.cli == "auto" {
        candidates.retain(is_worker);
        candidates = crate::cli_auth::keep_logged_in(&st.config, "auto", candidates).await?;
        // QC chạy test cần ghi tệp tạm: sandbox chỉ đọc của codex báo lỗi giả. CLI người dùng tự ghim vẫn được giữ.
        let tester = role.is_some_and(|r| r.pinned_cli().is_none() && (r.id == "dev-qa-tester" || r.def.permission == "verify"));
        let cooling = quotas.iter().any(|q| q.cli == "claude" && q.cooldown_until.is_some_and(|u| u > unix_now()));
        if tester && !cooling {
            candidates.sort_by_key(|c| c.cli != "claude");
        }
    }
    let chosen = candidates.into_iter().find(is_worker)
        .ok_or_else(|| AppError::BadRequest(UNSUPPORTED.into()))?;
    req.cli = chosen.cli;
    req.model = Some(chosen.model);
    Ok(chosen.effort)
}
