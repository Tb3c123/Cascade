//! Phần DB của điều lệnh: tìm phiên, khóa 1 Factory / cây mã và chuyển phiên trong một giao dịch.
use super::{crew, db_err, plan_lock, repo, FactorySnapshot};
use crate::auth::{random_hex, unix_now};
use crate::config::AppConfig;
use crate::db::thread_repo::{self, ThreadRow};
use crate::error::AppError;
use crate::worktree::store::{self, Worktree};
use rusqlite::{params, Connection, OptionalExtension};

pub enum Located {
    /// Đã điều lệnh trước đó: trả nguyên Thread cũ.
    Done(Box<FactorySnapshot>),
    /// `tree`: thư mục cây mã chính mà Thread Factory sẽ làm việc.
    Ready { source: Box<ThreadRow>, snap: Box<FactorySnapshot>, tree: Option<String> },
}

fn latest_dispatched(conn: &Connection, source: &str) -> Result<Option<String>, AppError> {
    conn.query_row(
        "SELECT id FROM crew_sessions WHERE source_thread_id = ?1 AND mode = 'factory'
         ORDER BY created_at DESC, rowid DESC LIMIT 1",
        params![source], |r| r.get(0),
    ).optional().map_err(db_err)
}

fn movable(snap: &FactorySnapshot, source: &str) -> Result<(), AppError> {
    if snap.thread_id != source {
        return Err(AppError::NotFound("Không tìm thấy phiên Factory.".into()));
    }
    if snap.status != "proposed" {
        return Err(AppError::Conflict("Chỉ chuyển được kế hoạch đang chờ PO duyệt.".into()));
    }
    Ok(())
}

pub fn locate(conn: &Connection, source_id: &str, session_id: Option<&str>) -> Result<Located, AppError> {
    let missing = || AppError::NotFound("Không tìm thấy phiên Factory.".into());
    let source = thread_repo::get_thread(conn, source_id)?
        .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
    let snap = match session_id {
        Some(id) => {
            let s = repo::get(conn, id)?;
            if s.source_thread_id.as_deref() == Some(source_id) && s.thread_id != source_id {
                return Ok(Located::Done(Box::new(s)));
            }
            s
        }
        None => match repo::get_latest(conn, source_id)? {
            Some(s) if s.status == "proposed" => s,
            other => match latest_dispatched(conn, source_id)? {
                Some(id) => return Ok(Located::Done(Box::new(repo::get(conn, &id)?))),
                None => other.ok_or_else(missing)?,
            },
        },
    };
    movable(&snap, source_id)?;
    if source.workflow != "chat" {
        return Err(AppError::Conflict("Chỉ điều lệnh được từ phòng Trao đổi.".into()));
    }
    // Chat nguồn đang ở nhánh riêng thì Factory về kho chính: nhánh đó mất theo khi xóa chat.
    let tree = store::get(conn, source_id)?.map(|w| w.repo_path).or_else(|| source.workspace_path.clone());
    Ok(Located::Ready { source: Box::new(source), snap: Box::new(snap), tree })
}

/// Cây mã chính (không tính Thread có worktree riêng) đã có dây chuyền đang chạy.
pub fn tree_busy(conn: &Connection, tree: &str) -> Result<bool, AppError> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM crew_sessions s JOIN threads t ON t.id = s.thread_id
           WHERE s.mode = 'factory' AND s.status = 'active' AND t.workspace_path = ?1
             AND NOT EXISTS (SELECT 1 FROM thread_worktrees w WHERE w.thread_id = t.id))",
        params![tree], |r| r.get(0),
    ).map_err(db_err)
}

pub struct Move {
    pub source_id: String,
    pub session_id: String,
    pub row: ThreadRow,
    pub worktree: Option<Worktree>,
    pub plan_copy: Option<String>,
    pub brief: String,
}

/// `None` = cây mã chính đang bận. Kiểm lại trạng thái vì PO có thể vừa hủy đề xuất.
pub fn commit(conn: &Connection, cfg: &AppConfig, m: Move) -> Result<Option<FactorySnapshot>, AppError> {
    let tx = conn.unchecked_transaction().map_err(db_err)?;
    let snap = repo::get(&tx, &m.session_id)?;
    movable(&snap, &m.source_id)?;
    let tree = m.row.workspace_path.as_deref().filter(|_| m.worktree.is_none());
    if tree.map(|t| tree_busy(&tx, t)).transpose()?.unwrap_or(false) {
        return Ok(None);
    }
    let now = unix_now();
    thread_repo::create_thread(&tx, &m.row)?;
    if let Some(w) = &m.worktree {
        store::insert(&tx, w, now)?;
    }
    let text = super::packet::message(&snap, &m.source_id, m.plan_copy.as_deref(), &m.brief);
    tx.execute(
        "INSERT INTO messages (id, thread_id, seq, run_id, role, content, status, created_at)
         VALUES (?1, ?2, 1, ?3, 'user', ?4, 'complete', ?5)",
        params![format!("msg_{}", random_hex::<8>()?), m.row.id, format!("dispatch_{}", m.session_id), text, now],
    ).map_err(db_err)?;
    tx.execute(
        "UPDATE crew_sessions SET thread_id = ?2, source_thread_id = ?3, plan_snapshot_path = ?4,
           source_seq = (SELECT COALESCE(MAX(seq), 0) FROM messages WHERE thread_id = ?3),
           status = 'active', gate = NULL, stop_reason = NULL, rev = rev + 1, updated_at = ?5 WHERE id = ?1",
        params![m.session_id, m.row.id, m.source_id, m.plan_copy, now],
    ).map_err(db_err)?;
    plan_lock::lock(&tx, &snap, now)?;
    crew::capture(&tx, cfg, &m.session_id, &m.row.id)?;
    let moved = repo::get(&tx, &m.session_id)?;
    tx.commit().map_err(db_err)?;
    Ok(Some(moved))
}
