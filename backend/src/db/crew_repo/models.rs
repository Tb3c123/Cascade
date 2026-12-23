//! Kiểu dữ liệu của Bàn tròn và danh bạ tên cố định theo vai trò.
use super::CrewUsage;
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
    /// Ước lượng % quota 5h, tính từ thành viên và số vòng (không lưu DB).
    pub est_quota_pct: f64,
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
    pub usage: CrewUsage,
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

/// Trần một gói P2P của Lean Crew.
pub const MAX_CONTENT_BYTES: usize = 1500;

/// Cắt ở ranh giới ký tự để không làm vỡ UTF-8.
pub fn cap_content(mut text: String) -> String {
    if text.len() > MAX_CONTENT_BYTES {
        let mut end = MAX_CONTENT_BYTES;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    text
}

fn short_role(role: &str) -> String {
    let key = role.trim().to_lowercase();
    key.strip_prefix("dev-").unwrap_or(&key).to_string()
}

/// Lean Crew: lead 0.5; ghế sửa mã 3.0; qa/docs/review/light 1.0. Nhân nửa số vòng (tối thiểu 1), trần 99.
pub fn est_quota_pct(members: &[CrewMember], rounds: i64) -> f64 {
    let workers: f64 = members.iter().map(|m| match short_role(&m.role).as_str() {
        "lead" | "pm-lead" => 0.0,
        "qa" | "docs" | "review" | "reporter" | "light" => 1.0,
        _ => 3.0,
    }).sum();
    let factor = (rounds as f64 / 2.0).max(1.0);
    ((0.5 + workers) * factor).min(99.0)
}

pub fn default_member_name(role: &str) -> &'static str {
    match short_role(role).as_str() {
        "lead" | "pm-lead" => LEAD,
        "architect" => "Sofia",
        "backend" => "Marcus",
        "frontend" => "Elena",
        "qa" => "Devon",
        "review" => "Lucas",
        "docs" => "Noah",
        "reporter" => "Claire",
        _ => "Alex",
    }
}
