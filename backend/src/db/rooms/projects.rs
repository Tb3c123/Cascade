//! Dự án của phòng (Host), Git Target hiệu lực của Issue, và cấu hình chỉ lưu trên máy này.
use super::{err, list, Room};
use crate::db::rooms::work::Issue;
use crate::error::AppError;
use crate::rooms::git_target::GitTarget;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Project {
    pub id: String,
    pub room_id: String,
    pub name: String,
    pub git_repo_url: String,
    pub git_base_branch: String,
    pub git_push_mode: String,
    pub archived_at: Option<i64>,
    pub created_at: i64,
}

/// Bản chụp Project + Git Target dùng cho hash, phản hồi, lời giao việc và `target_json`.
#[derive(Debug, Serialize)]
pub struct Target {
    pub project_id: String,
    pub project_name: String,
    #[serde(flatten)]
    pub git: GitTarget,
}

const COLS: &str = "id, room_id, name, git_repo_url, git_base_branch, git_push_mode, archived_at, created_at";

fn row(r: &Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: r.get(0)?, room_id: r.get(1)?, name: r.get(2)?, git_repo_url: r.get(3)?,
        git_base_branch: r.get(4)?, git_push_mode: r.get(5)?, archived_at: r.get(6)?, created_at: r.get(7)?,
    })
}

pub fn get(c: &Connection, room_id: &str, id: &str) -> Result<Project, AppError> {
    let sql = format!("SELECT {COLS} FROM team_room_projects WHERE room_id = ?1 AND id = ?2");
    c.query_row(&sql, [room_id, id], row)
        .optional()
        .map_err(err)?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy dự án trong phòng này.".into()))
}

/// Dự án còn dùng được: tạo Issue mới, chuyển Issue vào, hoặc nhận việc.
pub fn get_active(c: &Connection, room_id: &str, id: &str) -> Result<Project, AppError> {
    let p = get(c, room_id, id)?;
    if p.archived_at.is_some() {
        return Err(AppError::Conflict("Dự án đã lưu trữ, không nhận thêm việc.".into()));
    }
    Ok(p)
}

pub fn list_for(c: &Connection, room_id: &str) -> Result<Vec<Project>, AppError> {
    let sql = format!("SELECT {COLS} FROM team_room_projects WHERE room_id = ?1 ORDER BY created_at, rowid");
    list(c, &sql, [room_id], row)
}

/// Thêm mới hoặc ghi đè các trường Host được sửa.
pub fn save(c: &Connection, p: &Project) -> Result<(), AppError> {
    let sql = format!(
        "INSERT INTO team_room_projects ({COLS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT(id) DO UPDATE SET
         name = ?3, git_repo_url = ?4, git_base_branch = ?5, git_push_mode = ?6, archived_at = ?7"
    );
    let args = params![p.id, p.room_id, p.name, p.git_repo_url, p.git_base_branch, p.git_push_mode, p.archived_at, p.created_at];
    c.execute(&sql, args).map_err(err)?;
    Ok(())
}

/// Đã có Issue thì chỉ được lưu trữ, để Issue không mất Git Target.
pub fn delete(c: &Connection, room_id: &str, id: &str) -> Result<(), AppError> {
    get(c, room_id, id)?;
    let sql = "SELECT EXISTS(SELECT 1 FROM team_issues WHERE room_id = ?1 AND project_id = ?2)";
    if c.query_row(sql, [room_id, id], |r| r.get(0)).map_err(err)? {
        return Err(AppError::Conflict("Dự án đã có Issue nên chỉ lưu trữ được, không xóa.".into()));
    }
    c.execute("DELETE FROM team_room_projects WHERE room_id = ?1 AND id = ?2", [room_id, id]).map_err(err)?;
    c.execute("DELETE FROM team_local_projects WHERE host_url = '' AND room_id = ?1 AND project_id = ?2", [room_id, id])
        .map_err(err)?;
    Ok(())
}

/// Issue không có dự án thì theo Git của phòng; có mà không tìm thấy thì báo lỗi, KHÔNG rơi về phòng.
pub fn effective_target(c: &Connection, room: &Room, issue: &Issue) -> Result<Target, AppError> {
    let project_id = issue.project_id.clone();
    if project_id.is_empty() {
        return Ok(Target { project_id, project_name: String::new(), git: GitTarget::of(room) });
    }
    let p = get(c, &room.id, &project_id)?;
    let git = GitTarget { git_repo_url: p.git_repo_url, git_base_branch: p.git_base_branch, git_push_mode: p.git_push_mode };
    Ok(Target { project_id, project_name: p.name, git })
}
