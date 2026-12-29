//! Clone Dự án cục bộ và gắn thư mục mặc định của phòng: chỉ phiên đăng nhập máy này, không CORS.
use super::input::{optional, required, Input};
use crate::auth::middleware::AuthSession;
use crate::db::rooms::{self, joined};
use crate::error::AppError;
use crate::rooms::clone::{self, git, job, Bind};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::json;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct RoomKey {
    joined_room_id: String,
    host_url: String,
    room_id: String,
}

/// Phòng phải có thật trên máy này; `host_url` gửi lên chỉ được dùng khi khớp phòng đã tham gia.
fn bind(c: &Connection, r: &RoomKey, project_id: Option<String>) -> Result<Bind, AppError> {
    let (host_url, room_id) = if r.joined_room_id.is_empty() {
        (r.host_url.trim().trim_end_matches('/').to_string(), r.room_id.clone())
    } else {
        let found = joined::list_all(c)?.into_iter().find(|j| j.id == r.joined_room_id);
        let j = found.ok_or_else(|| AppError::NotFound("Máy này không còn ở trong phòng đó.".into()))?;
        (j.host_url, j.room_id)
    };
    let bind = Bind { host_url, room_id, project_id };
    clone::check_room(c, &bind)?;
    Ok(bind)
}

#[derive(Deserialize)]
pub struct CloneReq {
    #[serde(flatten)]
    room: RoomKey,
    #[serde(default)]
    project_id: String,
    url: String,
    #[serde(default)]
    branch: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    link_existing: bool,
    #[serde(default)]
    use_login: bool,
}

pub async fn create(State(st): State<AppState>, AuthSession(_): AuthSession, Input(req): Input<CloneReq>) -> Result<Response, AppError> {
    let repo = git::check_url(&req.url)
        .ok_or_else(|| AppError::BadRequest("Chỉ nhận địa chỉ https:// tới máy công khai, không kèm tài khoản hay token.".into()))?;
    let branch = git::check_branch(&req.branch).map_err(|m| AppError::BadRequest(m.into()))?;
    let (name, slug) = clone::check_name(&req.name, &repo.url)?;
    let project = Some(optional(&req.project_id, "Mã dự án", 64)?).filter(|p| !p.is_empty());
    let bind = st.db.run(move |c| bind(c, &req.room, project)).await?;
    let plan = job::Plan { bind, name, slug, repo, branch, link_existing: req.link_existing, use_login: req.use_login };
    Ok(match job::start(&st, plan).await? {
        job::Start::Job(id) => (StatusCode::ACCEPTED, Json(json!({ "job_id": id }))).into_response(),
        job::Start::Existing(dir) => {
            let error = "Thư mục đã tồn tại cùng origin. Bạn có thể liên kết thư mục có sẵn.";
            (StatusCode::CONFLICT, Json(json!({ "code": "existing_repo", "dir": dir, "error": error }))).into_response()
        }
    })
}

fn found(view: Option<job::JobView>) -> Result<Json<job::JobView>, AppError> {
    view.map(Json).ok_or_else(|| AppError::NotFound("Không tìm thấy việc clone (có thể máy chủ vừa khởi động lại).".into()))
}

pub async fn status(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Result<Json<job::JobView>, AppError> {
    found(st.clones.view(&id))
}

pub async fn cancel(State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>) -> Result<Json<job::JobView>, AppError> {
    found(st.clones.cancel(&id).await)
}

#[derive(Deserialize)]
pub struct WorkspaceReq {
    #[serde(flatten)]
    room: RoomKey,
    #[serde(default)]
    workspace_id: Option<String>,
}

/// Rỗng hoặc `null` để bỏ gắn. Không phát sự kiện ra phòng.
pub async fn put_workspace(State(st): State<AppState>, AuthSession(_): AuthSession, Input(req): Input<WorkspaceReq>) -> Result<StatusCode, AppError> {
    required(if req.room.joined_room_id.is_empty() { &req.room.room_id } else { &req.room.joined_room_id }, "Mã phòng", 64)?;
    let ws = super::local::workspace(&st, req.workspace_id.as_deref().unwrap_or("")).await?;
    st.db
        .run(move |c| {
            let b = bind(c, &req.room, None)?;
            let ws = Some(ws.as_str()).filter(|w| !w.is_empty());
            if b.host_url.is_empty() {
                rooms::set_workspace(c, &b.room_id, ws)
            } else {
                joined::set_workspace(c, &b.host_url, &b.room_id, ws)
            }
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
