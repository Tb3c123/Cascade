//! Kho Issue của phòng; Agent, Run, Artifact và Inbox ở module con.
pub mod agents;
pub mod artifacts;
pub mod claim;
pub mod inbox;
pub mod peer;
pub mod runs;

use super::{err, list};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Issue {
    pub id: String,
    pub room_id: String,
    pub seq_no: i64,
    /// Mã hiển thị, ví dụ `WED-1`.
    pub code: String,
    pub title: String,
    pub description: String,
    pub status: String,
    pub priority: String,
    pub assignee_member_id: String,
    pub assignee_agent_id: String,
    pub assignee_label: String,
    pub created_by: String,
    pub external_ref: String,
    pub branch: String,
    pub report_url: String,
    pub created_at: i64,
    pub updated_at: i64,
    /// Tiêu đề hoặc mô tả từng do máy khác Host viết: lượt chạy trên Host phải bị hạn chế.
    #[serde(skip)]
    pub external_content: bool,
    /// Rỗng = theo Git Target của phòng.
    pub project_id: String,
    /// Kênh nhận kết quả, rỗng = mặc định. Chỉ ghi lúc tạo và không tính vào `content_hash`.
    pub channel_id: String,
}

impl Issue {
    pub fn new(id: String, room_id: String, now: i64) -> Self {
        Self {
            id, room_id, status: "todo".into(), priority: "medium".into(),
            created_at: now, updated_at: now, ..Self::default()
        }
    }

    /// Luồng giao Agent cũ không biết map dự án và Git Target riêng nên không được chạy.
    pub fn reject_project(&self) -> Result<(), AppError> {
        if self.project_id.is_empty() {
            return Ok(());
        }
        Err(AppError::Conflict("Issue thuộc một dự án của phòng: hãy dùng nút Nhận việc, chưa giao cho Agent được.".into()))
    }
}

const SELECT: &str = "SELECT i.id, i.room_id, i.seq_no, r.issue_prefix || '-' || i.seq_no, i.title,
    i.description, i.status, i.priority, i.assignee_member_id, i.assignee_agent_id, i.assignee_label,
    i.created_by, i.external_ref, i.branch, i.report_url, i.created_at, i.updated_at,
    i.external_content, i.project_id, i.channel_id
    FROM team_issues i JOIN team_rooms r ON r.id = i.room_id";

fn row(r: &Row<'_>) -> rusqlite::Result<Issue> {
    Ok(Issue {
        id: r.get(0)?, room_id: r.get(1)?, seq_no: r.get(2)?, code: r.get(3)?, title: r.get(4)?,
        description: r.get(5)?, status: r.get(6)?, priority: r.get(7)?, assignee_member_id: r.get(8)?,
        assignee_agent_id: r.get(9)?, assignee_label: r.get(10)?, created_by: r.get(11)?,
        external_ref: r.get(12)?, branch: r.get(13)?, report_url: r.get(14)?, created_at: r.get(15)?,
        updated_at: r.get(16)?, external_content: r.get(17)?, project_id: r.get(18)?,
        channel_id: r.get(19)?,
    })
}

pub fn find(conn: &Connection, room_id: &str, id: &str) -> Result<Option<Issue>, AppError> {
    let sql = format!("{SELECT} WHERE i.room_id = ?1 AND i.id = ?2");
    conn.query_row(&sql, [room_id, id], row).optional().map_err(err)
}

pub fn get(conn: &Connection, room_id: &str, id: &str) -> Result<Issue, AppError> {
    find(conn, room_id, id)?.ok_or_else(|| AppError::NotFound("Không tìm thấy Issue trong phòng này.".into()))
}

pub fn list_for(conn: &Connection, room_id: &str) -> Result<Vec<Issue>, AppError> {
    let sql = format!("{SELECT} WHERE i.room_id = ?1 ORDER BY i.seq_no");
    list(conn, &sql, [room_id], row)
}

/// Cấp số thứ tự của phòng rồi ghi; điền `seq_no` và `code` vào `issue`.
pub fn insert(conn: &Connection, i: &mut Issue) -> Result<(), AppError> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let sql = "UPDATE team_rooms SET issue_seq = issue_seq + 1 WHERE id = ?1 RETURNING issue_seq, issue_prefix";
    let (seq, prefix): (i64, String) = tx.query_row(sql, [&i.room_id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
    (i.seq_no, i.code) = (seq, format!("{prefix}-{seq}"));
    tx.execute(
        "INSERT INTO team_issues (id, room_id, seq_no, title, created_by, external_ref, created_at, updated_at, channel_id)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![i.id, i.room_id, i.seq_no, i.title, i.created_by, i.external_ref, i.created_at, i.updated_at, i.channel_id],
    )
    .map_err(err)?;
    update(&tx, i)?;
    tx.commit().map_err(err)
}

/// Ghi Issue; `done_at` đặt khi vào `done`, xóa khi mở lại, và đồng bộ sang các chat của Issue.
pub fn update(conn: &Connection, i: &Issue) -> Result<(), AppError> {
    let tx = conn.is_autocommit().then(|| conn.unchecked_transaction()).transpose().map_err(err)?;
    let done_at: Option<i64> = conn.query_row(
        "UPDATE team_issues SET title = ?2, description = ?3, status = ?4, priority = ?5,
           assignee_member_id = ?6, assignee_agent_id = ?7, assignee_label = ?8, branch = ?9,
           report_url = ?10, updated_at = ?11, external_content = ?12, project_id = ?13,
           done_at = CASE WHEN ?4 = 'done' THEN COALESCE(done_at, ?14) END WHERE id = ?1 RETURNING done_at",
        params![i.id, i.title, i.description, i.status, i.priority, i.assignee_member_id,
            i.assignee_agent_id, i.assignee_label, i.branch, i.report_url, i.updated_at, i.external_content, i.project_id, crate::auth::unix_now()],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)?
    .flatten();
    super::issue_threads::set_done_at(conn, "", &i.room_id, &i.id, done_at)?;
    tx.map_or(Ok(()), |t| t.commit().map_err(err))
}

/// Đưa Issue theo kết quả lượt: Agent không tự chốt `done`; người đã chốt thì giữ nguyên.
pub fn settle(conn: &Connection, run: &runs::Run) -> Result<Issue, AppError> {
    let mut issue = get(conn, &run.room_id, &run.issue_id)?;
    if run.status == "completed" && issue.status != "done" {
        issue.status = "in_review".into();
        if !run.branch.is_empty() { issue.branch = run.branch.clone(); }
    } else if issue.status == "in_progress" {
        issue.status = "todo".into();
    }
    if !run.artifact_id.is_empty() {
        issue.report_url = format!("/api/rooms/{}/artifacts/{}", run.room_id, run.artifact_id);
    }
    issue.updated_at = crate::auth::unix_now();
    update(conn, &issue)?;
    Ok(issue)
}
