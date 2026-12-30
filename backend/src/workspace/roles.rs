//! 1:1 Role mapping for HomeNas (departments) vs Standalone Projects (12 Micro-Agents).

use crate::config::AppConfig;
use crate::error::AppError;
use crate::storage::linked_ws::LinkedWorkspace;
use crate::workspace::discovery::discover_with_linked;
use serde::Serialize;
use serde_yaml::Value;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
pub struct AgentRoleInfo {
    pub id: String,
    pub display_name: String,
    pub group: String,
    pub responsibility: String,
    pub memory_file: Option<String>,
}

pub const MICRO_AGENTS: &[(&str, &str, &str, &str)] = &[
    ("dev-pm-lead", "Lead / PM", "Product & Design", "Điều phối & Spec"),
    ("dev-ba", "BA", "Product & Design", "Nghiệp vụ & Edge cases"),
    ("dev-ux-ui", "UX/UI", "Product & Design", "User flow, Design System, WCAG AA"),
    ("dev-architect", "Architect", "Architecture & Coding", "Clean/Hexagonal/ADR/API Contract"),
    ("dev-backend", "Backend", "Architecture & Coding", "Backend API, DB & Services"),
    ("dev-frontend", "Frontend", "Architecture & Coding", "Web UI & State"),
    ("dev-refactor", "Refactor", "Architecture & Coding", "Code Review & chống phình dòng"),
    ("dev-qa-tester", "QA Tester", "QA, Security & Delivery", "TDD Red-Green-Refactor"),
    ("dev-security-reviewer", "Security Reviewer", "QA, Security & Delivery", "OWASP/STRIDE/Secrets"),
    ("dev-devops", "DevOps", "QA, Security & Delivery", "Docker/CI-CD/Rollback"),
    ("dev-docs-curator", "Docs Curator", "QA, Security & Delivery", "Docs/Mermaid/Changelog"),
    ("dev-reporter", "Reporter", "QA, Security & Delivery", "Báo cáo HTML & check.py"),
];

pub fn list_roles_for_workspace(
    config: &AppConfig,
    workspace_id: Option<&str>,
) -> Result<Vec<AgentRoleInfo>, AppError> {
    list_roles_with_linked(config, &[], workspace_id)
}

pub fn list_roles_with_linked(
    config: &AppConfig,
    linked: &[LinkedWorkspace],
    workspace_id: Option<&str>,
) -> Result<Vec<AgentRoleInfo>, AppError> {
    let ws = workspace_id.map(str::trim).filter(|s| !s.is_empty());
    match ws {
        None | Some("sandbox") => Ok(vec![AgentRoleInfo {
            id: "free".to_string(),
            display_name: "Tự do (Không ép vai trò)".to_string(),
            group: "Sandbox".to_string(),
            responsibility: "Trò chuyện, tra cứu và thử nghiệm tự do.".to_string(),
            memory_file: None,
        }]),
        Some("__root__") => Ok(vec![AgentRoleInfo {
            id: "director".to_string(),
            display_name: "Alex (Director — Toàn Workspace)".to_string(),
            group: "Cross-Project".to_string(),
            responsibility: format!("Điều phối liên dự án trên {}.", config.workspace_root.display()),
            memory_file: Some("./shared/memory/USER.md".to_string()),
        }]),
        Some(id) => {
            let projects = discover_with_linked(&config.workspace_root, linked)?;
            let proj = projects
                .into_iter()
                .find(|p| p.id.eq_ignore_ascii_case(id))
                .ok_or_else(|| AppError::NotFound(format!("Không tìm thấy workspace '{id}'.")))?;
            if proj.kind == "homenas_ops" {
                Ok(read_homenas_departments(&proj.dir))
            } else {
                Ok(standalone_micro_agents())
            }
        }
    }
}

fn read_homenas_departments(dir: &Path) -> Vec<AgentRoleInfo> {
    let raw = match fs::read_to_string(dir.join("project.yaml")) {
        Ok(s) => s,
        Err(_) => return vec![],
    };
    let doc: Value = match serde_yaml::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return vec![],
    };
    let Some(depts) = doc.get("departments").and_then(Value::as_mapping) else {
        return vec![];
    };
    let mut out = Vec::new();
    for (k, v) in depts {
        let Some(role_id) = k.as_str() else { continue };
        let swimlane = v.get("swimlane").and_then(Value::as_str).unwrap_or("HomeNas Ops");
        let disp = v
            .get("display_name")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| default_homenas_name(role_id, swimlane));
        let mem = v.get("memory_file").and_then(Value::as_str).map(str::to_string);
        out.push(AgentRoleInfo {
            id: role_id.to_string(),
            display_name: disp,
            group: swimlane.to_string(),
            responsibility: format!("Nhân sự HomeNas ({swimlane})"),
            memory_file: mem,
        });
    }
    out
}

fn default_homenas_name(role_id: &str, swimlane: &str) -> String {
    match role_id {
        "director" => "Alex (Director)".to_string(),
        "dept-nas-ops" => "Marcus (NAS Ops)".to_string(),
        "dept-media" => "Elena (Media)".to_string(),
        "tech-secretary" => "Liam (Tech Secretary)".to_string(),
        other => format!("{other} ({swimlane})"),
    }
}

fn standalone_micro_agents() -> Vec<AgentRoleInfo> {
    MICRO_AGENTS
        .iter()
        .map(|(id, name, group, resp)| AgentRoleInfo {
            id: (*id).to_string(),
            display_name: (*name).to_string(),
            group: (*group).to_string(),
            responsibility: (*resp).to_string(),
            memory_file: Some("./memory/MEMORY.md".to_string()),
        })
        .collect()
}
