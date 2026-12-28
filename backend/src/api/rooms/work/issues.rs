//! Danh sách, tạo và cập nhật Issue.
use super::super::input::{link, new_id, optional, required, Input};
use super::super::peer::Peer;
use super::publish_issue;
use crate::auth::unix_now;
use crate::db::rooms::{channels, projects};
use crate::db::rooms::work::{self, agents, runs, Issue};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

const LIST_RUNS: i64 = 200;

#[derive(Deserialize)]
pub struct IssueReq {
    title: Option<String>,
    description: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    assignee_member_id: Option<String>,
    assignee_agent_id: Option<String>,
    assignee_label: Option<String>,
    external_ref: Option<String>,
    branch: Option<String>,
    report_url: Option<String>,
    project_id: Option<String>,
    /// Chỉ nhận lúc tạo; `PATCH` bỏ qua.
    channel_id: Option<String>,
}

fn one_of(value: String, allowed: &[&str], label: &str) -> Result<String, AppError> {
    if allowed.contains(&value.as_str()) {
        return Ok(value);
    }
    Err(AppError::BadRequest(format!("{label} phải là một trong: {}.", allowed.join(", "))))
}

/// Áp các trường được gửi lên, giữ nguyên trường vắng mặt.
fn apply(i: &mut Issue, req: IssueReq) -> Result<(), AppError> {
    if let Some(v) = req.title { i.title = required(&v, "Tiêu đề Issue", 300)?; }
    if let Some(v) = req.description { i.description = optional(&v, "Mô tả", 20_000)?; }
    if let Some(v) = req.status {
        i.status = one_of(v, &["backlog", "todo", "in_progress", "in_review", "done"], "Trạng thái")?;
    }
    if let Some(v) = req.priority { i.priority = one_of(v, &["urgent", "high", "medium", "low"], "Độ ưu tiên")?; }
    if let Some(v) = req.assignee_member_id { i.assignee_member_id = optional(&v, "Người phụ trách", 64)?; }
    if let Some(v) = req.assignee_agent_id { i.assignee_agent_id = optional(&v, "Agent phụ trách", 64)?; }
    if let Some(v) = req.assignee_label { i.assignee_label = optional(&v, "Tên người phụ trách", 60)?; }
    if let Some(v) = req.branch { i.branch = optional(&v, "Tên nhánh", 200)?; }
    if let Some(v) = req.report_url { i.report_url = link(&v)?; }
    if let Some(v) = req.project_id { i.project_id = optional(&v, "Dự án", 64)?; }
    Ok(())
}

pub async fn list(State(st): State<AppState>, Peer(me): Peer) -> Result<Json<Value>, AppError> {
    let out = st
        .db
        .run(move |c| Ok(json!({ "issues": work::list_for(c, &me.room_id)?, "runs": runs::recent(c, &me.room_id, LIST_RUNS)? })))
        .await?;
    Ok(Json(out))
}

pub async fn create(
    State(st): State<AppState>,
    Peer(me): Peer,
    Input(mut req): Input<IssueReq>,
) -> Result<(StatusCode, Json<Issue>), AppError> {
    let mut issue = Issue::new(new_id("is")?, me.room_id, unix_now());
    issue.external_content = me.role != "host";
    issue.created_by = me.id;
    issue.external_ref = optional(req.external_ref.as_deref().unwrap_or(""), "Mã liên kết ngoài", 200)?;
    issue.channel_id = optional(req.channel_id.as_deref().unwrap_or(""), "Kênh", 64)?;
    req.title = Some(req.title.unwrap_or_default());
    apply(&mut issue, req)?;
    let issue = st
        .db
        .run(move |c| {
            if !issue.assignee_agent_id.is_empty() {
                agents::get(c, &issue.room_id, &issue.assignee_agent_id)?;
            }
            if !issue.project_id.is_empty() {
                projects::get_active(c, &issue.room_id, &issue.project_id)?;
            }
            // Kênh lạ hoặc đã lưu trữ thì coi như mặc định.
            if !channels::is_open(c, &issue.room_id, &issue.channel_id)? {
                issue.channel_id.clear();
            }
            work::insert(c, &mut issue)?;
            Ok(issue)
        })
        .await?;
    publish_issue(&st, &issue);
    Ok((StatusCode::CREATED, Json(issue)))
}

pub async fn update(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, issue_id)): Path<(String, String)>,
    Input(req): Input<IssueReq>,
) -> Result<Json<Issue>, AppError> {
    let issue = st
        .db
        .run(move |c| {
            let mut issue = work::get(c, &me.room_id, &issue_id)?;
            let agent_before = issue.assignee_agent_id.clone();
            let written = (issue.title.clone(), issue.description.clone(), issue.project_id.clone());
            apply(&mut issue, req)?;
            if issue.project_id != written.2 {
                if me.role != "host" && runs::has_active(c, &issue.id)? {
                    return Err(AppError::Conflict("Issue đang có lượt chạy, chưa đổi dự án được.".into()));
                }
                if !issue.project_id.is_empty() {
                    projects::get_active(c, &me.room_id, &issue.project_id)?;
                }
            }
            issue.external_content |= me.role != "host" && written != (issue.title.clone(), issue.description.clone(), issue.project_id.clone());
            if issue.assignee_agent_id != agent_before && !issue.assignee_agent_id.is_empty() {
                agents::get(c, &me.room_id, &issue.assignee_agent_id)?;
            }
            issue.updated_at = unix_now();
            work::update(c, &issue)?;
            Ok(issue)
        })
        .await?;
    publish_issue(&st, &issue);
    Ok(Json(issue))
}
