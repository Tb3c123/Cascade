//! Áp vai vào một lượt chạy: nạp định nghĩa, siết quyền và ghi skill mặc định.

use super::{lookup as resolve, RoleItem};
use crate::config::AppConfig;
use crate::orchestrator::settings::OrchestratorSettings;
use crate::runner::stream::RunChannel;
use crate::skills::{self, live::assigned, record::{save, Owner}};
use crate::state::AppState;

/// Vai khớp tên được giao, kể cả đang tắt: nơi gọi quyết định bỏ qua hay từ chối.
pub async fn lookup(st: &AppState, ws: &str, role: &str) -> Option<RoleItem> {
    let routes = st.db.run(crate::orchestrator::settings::load_settings).await
        .unwrap_or_else(|_| OrchestratorSettings::default()).role_routes;
    resolve(&st.config, ws, role, &routes)
}

/// Quyền của vai chỉ siết thêm: chế độ `plan` của người gọi không bao giờ được nới ra.
pub fn effective_mode(role: Option<&RoleItem>, base: String) -> String {
    match role.map(|r| r.def.permission.as_str()) {
        Some("read_only") => "plan".into(),
        Some("verify") if base != "plan" => "verify".into(),
        _ => base,
    }
}

/// Đường dẫn `SKILL.md` có thật của các skill đang bật cho CLI này.
fn skill_paths(cfg: &AppConfig, cli: &str, slugs: &[String]) -> Vec<String> {
    let managed = skills::effective_skills(cfg);
    slugs.iter().filter_map(|s| skills::resolve(cfg, &managed, cli, s))
        .map(|p| cfg.shared_dir.join(p)).filter(|p| p.is_file()).map(|p| p.display().to_string()).collect()
}

/// Lời dặn chèn cho worker, kèm skill của vai. `skill_cli = None`: lượt từ máy khác, không đưa skill.
pub fn worker_note(cfg: &AppConfig, skill_cli: Option<&str>, role: Option<&RoleItem>) -> Option<String> {
    let role = role?;
    let mut note = if role.def.prompt.is_empty() { String::new() } else { super::mention::note("Vai trò", role) };
    let paths = skill_cli.map(|cli| skill_paths(cfg, cli, &role.def.skills)).unwrap_or_default();
    if !paths.is_empty() {
        note.push_str(&format!("[Skill của vai: đọc và làm theo trước khi bắt đầu]\n- {}\n\n", paths.join("\n- ")));
    }
    (!note.is_empty()).then_some(note)
}

pub async fn save_skills(st: &AppState, ch: Option<&RunChannel>, owner: Owner<'_>, cli: &str, role: Option<&RoleItem>) {
    let Some(role) = role else { return };
    for hit in assigned(&st.config, cli, &role.def.skills) { save(&st.db, ch, owner, "assigned", &hit).await; }
}
