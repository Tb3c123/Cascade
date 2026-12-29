//! Cấu hình chỉ của máy này (map dự án → thư mục, nhãn nhóm phòng): không CORS, không gửi về Host.
use super::input::{optional, required, Input};
use crate::auth::middleware::AuthSession;
use crate::db::rooms::{self, joined, local, projects};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use rusqlite::Connection;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct RoomRef {
    joined_room_id: Option<String>,
    room_id: Option<String>,
}

/// `(host_url, room_id)`; `host_url` luôn lấy từ CSDL qua `joined_room_id`, không nhận từ trình duyệt.
fn resolve(c: &Connection, r: &RoomRef) -> Result<(String, String), AppError> {
    if let Some(id) = r.joined_room_id.as_deref().filter(|v| !v.is_empty()) {
        let found = joined::list_all(c)?.into_iter().find(|j| j.id == id);
        let j = found.ok_or_else(|| AppError::NotFound("Máy này không còn ở trong phòng đó.".into()))?;
        return Ok((j.host_url, j.room_id));
    }
    let id = r.room_id.as_deref().unwrap_or("");
    rooms::get_room(c, id)?;
    Ok((String::new(), id.to_string()))
}

#[derive(Deserialize)]
pub struct ProjectReq {
    #[serde(flatten)]
    room: RoomRef,
    project_id: String,
    workspace_id: String,
}

/// Thư mục phải là một dự án có thật trên máy này; rỗng để bỏ map.
pub(super) async fn workspace(st: &AppState, raw: &str) -> Result<String, AppError> {
    let ws = optional(raw, "Thư mục dự án", 200)?;
    if ws.is_empty() {
        return Ok(ws);
    }
    if ws == "sandbox" || ws == "__root__" {
        return Err(AppError::BadRequest("Hãy chọn một thư mục dự án cụ thể, không dùng sandbox hay toàn bộ Workspace.".into()));
    }
    let linked = st.db.run(crate::storage::linked_ws::list).await?;
    let (id, _) = crate::workspace::resolve_workspace_cwd_with_linked(&st.config, &linked, Some(&ws), "team")?;
    Ok(id.unwrap_or(ws))
}

pub async fn put_project(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Input(req): Input<ProjectReq>,
) -> Result<StatusCode, AppError> {
    let ws = workspace(&st, &req.workspace_id).await?;
    let project = required(&req.project_id, "Mã dự án", 64)?;
    st.db
        .run(move |c| {
            let (host_url, room_id) = resolve(c, &req.room)?;
            // Phòng của máy khác thì không có danh sách dự án ở đây; chỉ phòng mình làm Host mới đối chiếu được.
            if host_url.is_empty() && !ws.is_empty() {
                projects::get(c, &room_id, &project)?;
            }
            local::set_project(c, &host_url, &room_id, &project, &ws)
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct GroupReq {
    #[serde(flatten)]
    room: RoomRef,
    group_label: String,
}

pub async fn put_group(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Input(req): Input<GroupReq>,
) -> Result<StatusCode, AppError> {
    let label = optional(&req.group_label, "Nhãn nhóm", 60)?;
    st.db
        .run(move |c| {
            let (host_url, room_id) = resolve(c, &req.room)?;
            local::set_group(c, &host_url, &room_id, &label)
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
