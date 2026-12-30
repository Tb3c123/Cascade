//! Goal và các mốc cố định của dây chuyền: kiểu JSON và kiểm đầu vào của đề xuất.
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const PENDING: &str = "pending";
pub const IN_PROGRESS: &str = "in_progress";
pub const DONE: &str = "done";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Milestone {
    pub id: String,
    pub title: String,
    pub stage: String,
    pub acceptance: String,
    pub status: String,
    #[serde(default)]
    pub summary: String,
    pub completed_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FactoryPlan {
    pub goal: String,
    pub plan_path: Option<String>,
    /// Lấy từ cột `plan_locked_at`; `None` khi PO chưa duyệt.
    #[serde(default)]
    pub locked_at: Option<i64>,
    pub milestones: Vec<Milestone>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct MilestoneInput {
    id: String,
    title: String,
    stage: String,
    acceptance: String,
}

fn bad<T>(msg: impl Into<String>) -> Result<T, AppError> { Err(AppError::BadRequest(msg.into())) }

fn field(value: &str, max: usize, label: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > max {
        return bad(format!("{label} không được trống và tối đa {max} ký tự."));
    }
    Ok(value.to_string())
}

/// Đề xuất thiếu hoặc sai thì từ chối, không tự đoán thay agent.
pub fn build(goal: &str, plan_path: Option<String>, input: Vec<MilestoneInput>) -> Result<FactoryPlan, AppError> {
    let goal = field(goal, 2000, "goal")?;
    if goal.chars().count() < 10 {
        return bad("goal phải mô tả mục tiêu đích, ít nhất 10 ký tự.");
    }
    if !(2..=10).contains(&input.len()) {
        return bad("milestones phải có từ 2 đến 10 mốc theo đúng thứ tự thực hiện.");
    }
    let mut seen = BTreeSet::new();
    let mut milestones: Vec<Milestone> = Vec::with_capacity(input.len());
    for m in input {
        let id = field(&m.id, 40, "id của mốc")?;
        if !seen.insert(id.to_ascii_lowercase()) {
            return bad(format!("id mốc bị trùng: {id}."));
        }
        if !super::state::STAGES.contains(&m.stage.as_str()) {
            return bad(format!("Mốc {id}: stage phải là plan, dev, qc hoặc deliver."));
        }
        // Mốc Deliver chỉ mở sau khi PO bấm Chốt & Deliver nên phải nằm cuối.
        if m.stage != "deliver" && milestones.last().is_some_and(|p| p.stage == "deliver") {
            return bad(format!("Mốc {id}: các mốc deliver phải nằm cuối danh sách."));
        }
        milestones.push(Milestone {
            title: field(&m.title, 200, &format!("Mốc {id}: title"))?,
            acceptance: field(&m.acceptance, 1000, &format!("Mốc {id}: acceptance"))?,
            stage: m.stage, status: PENDING.into(), summary: String::new(), completed_at: None, id,
        });
    }
    if milestones[0].stage == "deliver" {
        return bad("Mốc đầu tiên không được thuộc tầng deliver.");
    }
    let plan_path = plan_path.map(|p| p.trim().chars().take(300).collect::<String>()).filter(|p| !p.is_empty());
    Ok(FactoryPlan { goal, plan_path, locked_at: None, milestones })
}
