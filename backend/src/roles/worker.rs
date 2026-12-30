//! Áp vai vào một lượt chạy: nạp định nghĩa, siết quyền và ghi skill mặc định.

use super::{resolve_one, RoleItem};
use crate::orchestrator::settings::OrchestratorSettings;
use crate::runner::stream::RunChannel;
use crate::skills::{live::assigned, record::{save, Owner}};
use crate::state::AppState;

/// Vai đang bật khớp tên được giao; không khớp thì chạy như cũ.
pub async fn load(st: &AppState, ws: &str, role: &str) -> Option<RoleItem> {
    let routes = st.db.run(crate::orchestrator::settings::load_settings).await
        .unwrap_or_else(|_| OrchestratorSettings::default()).role_routes;
    resolve_one(&st.config, ws, role, &routes).filter(|r| r.def.enabled)
}

/// Quyền của vai chỉ siết thêm: chế độ `plan` của người gọi không bao giờ được nới ra.
pub fn effective_mode(role: Option<&RoleItem>, base: String) -> String {
    match role.map(|r| r.def.permission.as_str()) {
        Some("read_only") => "plan".into(),
        Some("verify") if base != "plan" => "verify".into(),
        _ => base,
    }
}

/// Lời dặn chèn cho worker; vai không có lời dặn thì bỏ qua.
pub fn worker_note(role: Option<&RoleItem>) -> Option<String> {
    role.filter(|r| !r.def.prompt.is_empty()).map(|r| super::mention::note("Vai trò", r))
}

pub async fn save_skills(st: &AppState, ch: Option<&RunChannel>, owner: Owner<'_>, cli: &str, role: Option<&RoleItem>) {
    let Some(role) = role else { return };
    for hit in assigned(&st.config, cli, &role.def.skills) { save(&st.db, ch, owner, "assigned", &hit).await; }
}
