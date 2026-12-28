//! Host quản lý dự án của phòng: mỗi dự án một Git Target riêng.
use super::git::{apply_git, GitReq};
use super::input::{new_id, required, Input};
use super::peer::Peer;
use crate::auth::unix_now;
use crate::db::rooms::projects::{self, Project};
use crate::error::AppError;
use crate::rooms::git_target::GitTarget;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct ProjectReq {
    name: Option<String>,
    archived: Option<bool>,
    #[serde(flatten)]
    git: GitReq,
}

/// Áp phần được gửi lên rồi kiểm cả bản ghi.
fn apply(p: &mut Project, req: ProjectReq) -> Result<(), AppError> {
    if let Some(v) = req.name {
        p.name = v;
    }
    p.name = required(&p.name, "Tên dự án", 80)?;
    apply_git(req.git, &mut p.git_repo_url, &mut p.git_base_branch, &mut p.git_push_mode)?;
    let git = GitTarget {
        git_repo_url: p.git_repo_url.clone(), git_base_branch: p.git_base_branch.clone(),
        git_push_mode: p.git_push_mode.clone(),
    };
    if !git.has_required_repo() {
        return Err(AppError::BadRequest("Dự án cần địa chỉ kho Git, trừ khi chế độ chỉ commit cục bộ (local).".into()));
    }
    if let Some(archived) = req.archived {
        // Lưu trữ lại lần nữa thì giữ mốc cũ.
        p.archived_at = archived.then(|| p.archived_at.unwrap_or_else(unix_now));
    }
    Ok(())
}

fn publish(st: &AppState, p: &Project) {
    st.rooms.publish(&p.room_id, json!({ "type": "project_upserted", "project": p }));
}

pub async fn create(
    State(st): State<AppState>,
    Peer(me): Peer,
    Input(req): Input<ProjectReq>,
) -> Result<(StatusCode, Json<Project>), AppError> {
    me.host_only()?;
    let mut project = Project {
        id: new_id("pj")?, room_id: me.room_id, name: String::new(), git_repo_url: String::new(),
        git_base_branch: "main".into(), git_push_mode: "branch".into(), archived_at: None, created_at: unix_now(),
    };
    apply(&mut project, req)?;
    let row = project.clone();
    st.db.run(move |c| projects::save(c, &row)).await?;
    publish(&st, &project);
    Ok((StatusCode::CREATED, Json(project)))
}

pub async fn update(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, id)): Path<(String, String)>,
    Input(req): Input<ProjectReq>,
) -> Result<Json<Project>, AppError> {
    me.host_only()?;
    let project = st
        .db
        .run(move |c| {
            let mut project = projects::get(c, &me.room_id, &id)?;
            apply(&mut project, req)?;
            projects::save(c, &project)?;
            Ok(project)
        })
        .await?;
    publish(&st, &project);
    Ok(Json(project))
}

pub async fn remove(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, id)): Path<(String, String)>,
) -> Result<StatusCode, AppError> {
    me.host_only()?;
    let (room, pid) = (me.room_id.clone(), id.clone());
    st.db.run(move |c| projects::delete(c, &room, &pid)).await?;
    st.rooms.publish(&me.room_id, json!({ "type": "project_deleted", "project_id": id }));
    Ok(StatusCode::NO_CONTENT)
}
