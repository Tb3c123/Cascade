//! Cấu hình chỉ của máy này: Project → thư mục, và nhãn nhóm phòng. `host_url` rỗng = phòng mình làm Host.
use super::{err, list};
use crate::error::AppError;
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct LocalProject {
    pub host_url: String,
    pub room_id: String,
    pub project_id: String,
    pub workspace_id: String,
}

#[derive(Debug, Serialize)]
pub struct Group {
    pub host_url: String,
    pub room_id: String,
    pub group_label: String,
}

/// `workspace_id` rỗng thì bỏ map.
pub fn set_project(c: &Connection, host_url: &str, room_id: &str, project_id: &str, workspace_id: &str) -> Result<(), AppError> {
    let sql = if workspace_id.is_empty() {
        "DELETE FROM team_local_projects WHERE host_url = ?1 AND room_id = ?2 AND project_id = ?3 AND ?4 = ''"
    } else {
        "INSERT OR REPLACE INTO team_local_projects (host_url, room_id, project_id, workspace_id) VALUES (?1,?2,?3,?4)"
    };
    c.execute(sql, [host_url, room_id, project_id, workspace_id]).map_err(err)?;
    Ok(())
}

/// Thư mục đã map cho dự án; chưa map thì không cho nhận việc.
pub fn require_workspace(c: &Connection, host_url: &str, room_id: &str, project_id: &str) -> Result<String, AppError> {
    let sql = "SELECT workspace_id FROM team_local_projects WHERE host_url = ?1 AND room_id = ?2 AND project_id = ?3";
    c.query_row(sql, [host_url, room_id, project_id], |r| r.get(0))
        .optional()
        .map_err(err)?
        .ok_or_else(|| AppError::Conflict("Máy này chưa chọn thư mục cho dự án của Issue. Hãy chọn thư mục rồi nhận việc.".into()))
}

pub fn projects(c: &Connection) -> Result<Vec<LocalProject>, AppError> {
    let sql = "SELECT host_url, room_id, project_id, workspace_id FROM team_local_projects ORDER BY host_url, room_id, project_id";
    list(c, sql, [], |r| {
        Ok(LocalProject { host_url: r.get(0)?, room_id: r.get(1)?, project_id: r.get(2)?, workspace_id: r.get(3)? })
    })
}

/// Nhãn rỗng thì bỏ phòng khỏi nhóm.
pub fn set_group(c: &Connection, host_url: &str, room_id: &str, label: &str) -> Result<(), AppError> {
    let sql = if label.is_empty() {
        "DELETE FROM team_local_rooms WHERE host_url = ?1 AND room_id = ?2 AND ?3 = ''"
    } else {
        "INSERT OR REPLACE INTO team_local_rooms (host_url, room_id, group_label) VALUES (?1,?2,?3)"
    };
    c.execute(sql, [host_url, room_id, label]).map_err(err)?;
    Ok(())
}

pub fn groups(c: &Connection) -> Result<Vec<Group>, AppError> {
    let sql = "SELECT host_url, room_id, group_label FROM team_local_rooms ORDER BY group_label, host_url, room_id";
    list(c, sql, [], |r| Ok(Group { host_url: r.get(0)?, room_id: r.get(1)?, group_label: r.get(2)? }))
}

/// Xóa hoặc rời phòng: bỏ toàn bộ cấu hình cục bộ của phòng đó.
pub fn forget_room(c: &Connection, host_url: &str, room_id: &str) -> Result<(), AppError> {
    for table in ["team_local_projects", "team_local_rooms"] {
        c.execute(&format!("DELETE FROM {table} WHERE host_url = ?1 AND room_id = ?2"), [host_url, room_id]).map_err(err)?;
    }
    Ok(())
}

/// Xóa Dự án: gỡ mọi liên kết phòng còn trỏ vào thư mục đó.
pub fn forget_workspace(c: &Connection, workspace_id: &str) -> Result<(), AppError> {
    for sql in [
        "DELETE FROM team_local_projects WHERE LOWER(workspace_id) = LOWER(?1)",
        "UPDATE team_local_agents SET workspace_id = '' WHERE LOWER(workspace_id) = LOWER(?1)",
        "UPDATE team_joined_rooms SET local_workspace_id = NULL WHERE LOWER(local_workspace_id) = LOWER(?1)",
        "UPDATE team_rooms SET workspace_id = NULL WHERE LOWER(workspace_id) = LOWER(?1)",
    ] {
        c.execute(sql, [workspace_id]).map_err(err)?;
    }
    Ok(())
}
