//! Kiểm tra dữ liệu Agent: phần chung và cấu hình chạy cục bộ.
use super::super::input::{optional, required};
use crate::api::thread_create::{validate_cli_pref, validate_mode};
use crate::config::AppConfig;
use crate::db::rooms::work::agents::{Agent, Local};
use crate::error::AppError;
use crate::workspace::catalog;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct AgentReq {
    name: Option<String>,
    role: Option<String>,
    cli: Option<String>,
    tier: Option<String>,
    execution_mode: Option<String>,
    workspace_id: Option<String>,
    instructions: Option<String>,
    skills: Option<Vec<String>>,
    enabled: Option<bool>,
    auto_claim: Option<bool>,
    daily_limit: Option<i64>,
}

/// Áp các trường được gửi lên; `local` chỉ được lưu khi người gọi là Host.
pub fn apply(cfg: &AppConfig, a: &mut Agent, local: &mut Local, req: AgentReq) -> Result<(), AppError> {
    if let Some(v) = req.name { a.name = required(&v, "Tên Agent", 60)?; }
    if let Some(v) = req.role { a.role = required(&v, "Vai trò", 60)?; }
    if let Some(v) = req.enabled { a.enabled = v; }
    if let Some(v) = req.tier { local.tier = v; }
    if let Some(v) = req.cli {
        local.cli = v.clone();
        a.cli_label = v;
    }
    validate_cli_pref(&a.cli_label, &local.tier)?;
    if let Some(v) = req.execution_mode {
        validate_mode(&v)?;
        local.execution_mode = v;
    }
    if let Some(v) = req.workspace_id { local.workspace_id = optional(&v, "Workspace", 100)?; }
    if let Some(v) = req.instructions { local.instructions = optional(&v, "Chỉ dẫn", 8_000)?; }
    if let Some(v) = req.skills { local.skills = catalog::validate_skills(&v, &catalog::load_skill_catalog(cfg)?)?; }
    if let Some(v) = req.auto_claim { local.auto_claim = v; }
    if let Some(v) = req.daily_limit { local.daily_limit = v.clamp(1, 100); }
    if local.auto_claim && !matches!(local.execution_mode.as_str(), "plan" | "edit") {
        return Err(AppError::BadRequest("Auto-claim chỉ hỗ trợ chế độ Plan hoặc Edit để đảm bảo an toàn.".into()));
    }
    Ok(())
}
