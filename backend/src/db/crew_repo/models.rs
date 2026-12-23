//! Kiểu dữ liệu của Bàn tròn và danh bạ tên cố định theo vai trò.
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct CrewSession {
    pub id: String,
    pub thread_id: String,
    pub title: String,
    pub mode: String,
    pub status: String,
    pub reason: String,
    pub est_rounds: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Serialize)]
pub struct CrewMember {
    pub id: String,
    pub session_id: String,
    pub name: String,
    pub role: String,
    pub cli: String,
    pub state: String,
    pub worktree_branch: Option<String>,
    pub thinking_summary: String,
    pub updated_at: i64,
}

#[derive(Serialize)]
pub struct CrewMessage {
    pub id: String,
    pub session_id: String,
    pub seq: i64,
    pub from_name: String,
    pub to_name: String,
    pub kind: String,
    pub round_no: i64,
    pub content: String,
    pub created_at: i64,
}

#[derive(Serialize)]
pub struct CrewSnapshot {
    pub session: CrewSession,
    pub members: Vec<CrewMember>,
    pub messages: Vec<CrewMessage>,
}

#[derive(Deserialize)]
pub struct PlanInput {
    pub title: String,
    pub mode: Option<String>,
    #[serde(default)]
    pub reason: String,
    pub est_rounds: Option<i64>,
    pub members: Vec<MemberInput>,
}

#[derive(Deserialize)]
pub struct MemberInput {
    pub role: String,
    pub cli: String,
    pub name: Option<String>,
    pub worktree_branch: Option<String>,
}

#[derive(Deserialize)]
pub struct MemberPatch {
    pub state: Option<String>,
    pub cli: Option<String>,
    pub worktree_branch: Option<String>,
    pub thinking_summary: Option<String>,
}

pub const LEAD: &str = "Arthur";

pub fn default_member_name(role: &str) -> &'static str {
    let key = role.trim().to_lowercase();
    match key.strip_prefix("dev-").unwrap_or(&key) {
        "lead" | "pm-lead" => LEAD,
        "architect" => "Sofia",
        "backend" => "Marcus",
        "frontend" => "Elena",
        "qa" => "Devon",
        "review" => "Lucas",
        "docs" => "Noah",
        _ => "Alex",
    }
}
