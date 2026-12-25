//! Tự nhận Issue không qua Agent: một câu UPDATE có điều kiện nên hai máy chỉ một máy được.
use super::runs::{self, Run};
use super::{get, Issue};
use crate::db::rooms::{err, Member};
use crate::error::AppError;
use rusqlite::{params, Connection};

pub fn self_claim(conn: &Connection, me: &Member, run: &Run) -> Result<Issue, AppError> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let sql = "UPDATE team_issues SET status = 'in_progress', assignee_member_id = ?2, assignee_label = ?3,
                 assignee_agent_id = '', updated_at = ?4
               WHERE id = ?1 AND room_id = ?5 AND status IN ('backlog','todo')";
    let args = params![run.issue_id, me.id, me.display_name, run.created_at, run.room_id];
    if tx.execute(sql, args).map_err(err)? == 0 {
        get(&tx, &run.room_id, &run.issue_id)?;
        return Err(AppError::Conflict("Việc này đã có máy khác nhận hoặc không còn ở trạng thái mở.".into()));
    }
    runs::insert_exclusive(&tx, run)?;
    tx.execute("UPDATE team_issue_runs SET claimed_by = ?2, lease_until = ?3 WHERE id = ?1", params![run.id, me.id, run.lease_until])
        .map_err(err)?;
    let issue = get(&tx, &run.room_id, &run.issue_id)?;
    tx.commit().map_err(err)?;
    Ok(issue)
}

/// Không mở được Thread: trả việc về `todo` và bỏ lượt vừa giữ.
pub fn release(conn: &Connection, run: &Run) -> Result<Issue, AppError> {
    runs::delete(conn, &run.id)?;
    let sql = "UPDATE team_issues SET status = 'todo', assignee_member_id = '', assignee_label = '' WHERE id = ?1";
    conn.execute(sql, [&run.issue_id]).map_err(err)?;
    get(conn, &run.room_id, &run.issue_id)
}

pub fn claimed_by(conn: &Connection, run_id: &str) -> Result<String, AppError> {
    conn.query_row("SELECT claimed_by FROM team_issue_runs WHERE id = ?1", [run_id], |r| r.get(0)).map_err(err)
}
