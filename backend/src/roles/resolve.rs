//! Gộp vai mẫu, ghi đè toàn cục và ghi đè dự án; kế thừa `role_routes` cũ cho vai chưa ghi đè.

use super::{defaults, store, RoleDef, RoleItem};
use crate::config::AppConfig;
use crate::orchestrator::settings::{OrchestratorSettings, RoleRoute};
use std::collections::{BTreeMap, BTreeSet};

type Routes = BTreeMap<String, RoleRoute>;

/// `ws` rỗng = chỉ toàn cục. Vai mẫu đứng trước theo thứ tự tầng, vai tự tạo đứng sau.
pub fn list(cfg: &AppConfig, ws: &str, role_routes: &Routes) -> Vec<RoleItem> {
    let stored = store::load(cfg);
    let project = stored.projects.get(&ws.to_ascii_lowercase()).cloned().unwrap_or_default();
    let base = defaults::builtin();
    let custom: BTreeSet<&String> = stored.global.keys().chain(project.keys())
        .filter(|id| !defaults::is_builtin(id)).collect();
    let item = |id: &str, default: Option<RoleDef>| {
        let (local, global, builtin) = (project.get(id), stored.global.get(id), default.is_some());
        let source = if local.is_some() { "project" } else if global.is_some() { "global" } else { "builtin" };
        let overridden = (local.is_some() && (builtin || global.is_some())) || (global.is_some() && builtin);
        let mut def = local.or(global).cloned().or(default)?;
        if source == "builtin" {
            if let Some(route) = role_routes.get(id) {
                (def.cli, def.tier) = (route.cli.clone(), route.tier.clone());
            }
        }
        Some(RoleItem { id: id.to_string(), def, builtin, source, overridden })
    };
    let mut out: Vec<RoleItem> = base.into_iter().filter_map(|(id, def)| item(id, Some(def))).collect();
    out.extend(custom.into_iter().filter_map(|id| item(id, None)));
    out
}

/// Khớp `id` trước, rồi tới alias; không phân biệt hoa thường.
pub fn find<'a>(roles: &'a [RoleItem], key: &str) -> Option<&'a RoleItem> {
    let key = key.trim();
    roles.iter().find(|r| r.id.eq_ignore_ascii_case(key))
        .or_else(|| roles.iter().find(|r| r.def.aliases.iter().any(|a| a.eq_ignore_ascii_case(key))))
}

/// Hàm tra vai duy nhất cho giao việc: nhận cả `@vai` và `dev-<bí danh>` (vd `dev-qa`). Gồm cả vai tắt.
pub fn lookup(cfg: &AppConfig, ws: &str, raw: &str, role_routes: &Routes) -> Option<RoleItem> {
    let roles = list(cfg, ws, role_routes);
    let key = raw.trim().trim_start_matches('@').to_ascii_lowercase();
    find(&roles, &key).or_else(|| key.strip_prefix("dev-").and_then(|short| find(&roles, short))).cloned()
}

/// Bản sao cấu hình router có CLI của vai đứng đầu; cooldown và đăng nhập vẫn do router xét.
pub fn prefer(
    settings: &OrchestratorSettings, role: &str, task_group: Option<&str>, cli: &str, tier: &str,
) -> OrchestratorSettings {
    let mut out = settings.clone();
    out.role_routes.insert(role.into(), RoleRoute { cli: cli.into(), tier: tier.into() });
    if let Some(task) = task_group.and_then(|g| out.task_routes.get_mut(g)) {
        task.cli_order.retain(|c| c != cli);
        task.cli_order.insert(0, cli.into());
    }
    out
}
