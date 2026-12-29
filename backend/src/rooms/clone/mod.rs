//! Clone Dự án cục bộ từ Teams Room: luật đặt tên, sổ việc, quét cấu hình agent và liên kết vào phòng.
pub mod git;
pub mod job;

use crate::config::AppConfig;
use crate::db::rooms::{self, joined, local, projects};
use crate::error::AppError;
use crate::storage::{linked_ws, protect};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::Notify;

/// Tệp ở gốc repo có thể điều khiển agent; có tệp nào thì chat đầu tiên nên ở chế độ plan.
const AGENT_CONFIGS: [&str; 7] = [
    ".mcp.json", "mcp.json", ".claude/settings.json", ".claude/settings.local.json", "AGENTS.md", "CLAUDE.md", "GEMINI.md",
];

/// Phòng nhận thư mục; `host_url` rỗng = phòng mình làm Host, `project_id` rỗng = thư mục mặc định của phòng.
#[derive(Clone, Debug)]
pub struct Bind {
    pub host_url: String,
    pub room_id: String,
    pub project_id: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct JobView {
    pub job_id: String,
    /// `running` | `done` | `error` | `cancelled`.
    pub status: &'static str,
    pub workspace_id: Option<String>,
    pub error: Option<String>,
    pub agent_configs: Vec<String>,
    pub default_plan: bool,
}

pub(crate) struct Job {
    pub(crate) target: PathBuf,
    pub(crate) view: JobView,
    pub(crate) cancel: Arc<Notify>,
}

#[derive(Default)]
pub struct CloneJobs(Mutex<HashMap<String, Job>>);

impl CloneJobs {
    pub(crate) fn lock(&self) -> MutexGuard<'_, HashMap<String, Job>> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn view(&self, id: &str) -> Option<JobView> { self.lock().get(id).map(|j| j.view.clone()) }

    /// Hủy và chờ dọn xong (tối đa 5 giây).
    pub async fn cancel(&self, id: &str) -> Option<JobView> {
        self.lock().get(id)?.cancel.notify_one();
        for _ in 0..100 {
            if self.view(id)?.status != "running" { break; }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        self.view(id)
    }

    pub async fn stop_all(&self) {
        let ids: Vec<String> = self.lock().keys().cloned().collect();
        for id in ids { self.cancel(&id).await; }
    }
}

/// `(tên, mã thư mục)`. Tên trống thì lấy đoạn cuối của địa chỉ kho.
pub fn check_name(raw: &str, url: &str) -> Result<(String, String), AppError> {
    let last = url.trim_end_matches('/').rsplit('/').next().unwrap_or("").trim_end_matches(".git");
    let raw = if raw.trim().is_empty() { last } else { raw };
    let (name, id) = linked_ws::sanitize_name(raw)?;
    let reserved = ["shared", "cascade", "sandbox", "__root__"];
    if reserved.contains(&id.as_str()) || protect::is_oracle_text(&name) || protect::is_oracle_text(&id) {
        return Err(AppError::BadRequest("Tên thư mục này được hệ thống giữ riêng, hãy đặt tên khác.".into()));
    }
    Ok((name, id))
}

pub fn scan_configs(dir: &Path) -> Vec<String> {
    let found = AGENT_CONFIGS.iter().filter(|f| dir.join(f).symlink_metadata().is_ok());
    found.map(|f| f.to_string()).collect()
}

/// Phòng (và dự án phụ, nếu máy này là Host) phải còn tồn tại.
pub fn check_room(c: &Connection, b: &Bind) -> Result<(), AppError> {
    if b.host_url.is_empty() {
        rooms::get_room(c, &b.room_id)?;
        if let Some(p) = &b.project_id {
            projects::get(c, &b.room_id, p)?;
        }
    } else if !joined::list_all(c)?.iter().any(|j| j.host_url == b.host_url && j.room_id == b.room_id) {
        return Err(AppError::NotFound("Máy này không còn ở trong phòng đó.".into()));
    }
    Ok(())
}

/// Ghi liên kết thư mục và gắn vào phòng trong một transaction; không tạo tệp nào trong repo.
/// `fresh` = repo vừa clone: không cho `project.yaml` của nó chọn mã dự án hay thẻ Kanboard.
pub fn link(c: &Connection, cfg: &AppConfig, b: &Bind, name: &str, slug: &str, dir: &Path, fresh: bool) -> Result<String, AppError> {
    let tx = c.unchecked_transaction().map_err(rooms::err)?;
    check_room(&tx, b)?;
    let id = match registered(&tx, cfg, dir, fresh)? {
        Some(id) => id,
        None => {
            let sql = "INSERT INTO linked_workspaces (id, name, dir, created_at, ignore_manifest) VALUES (?1,?2,?3,?4,1)";
            tx.execute(sql, params![slug, name, dir.to_string_lossy(), crate::auth::unix_now()])
                .map_err(|_| AppError::Conflict("Mã dự án đã được dùng cho thư mục khác.".into()))?;
            slug.to_string()
        }
    };
    match &b.project_id {
        Some(p) => local::set_project(&tx, &b.host_url, &b.room_id, p, &id)?,
        None if b.host_url.is_empty() => rooms::set_workspace(&tx, &b.room_id, Some(&id))?,
        None => joined::set_workspace(&tx, &b.host_url, &b.room_id, Some(&id))?,
    }
    tx.commit().map_err(rooms::err)?;
    Ok(id)
}

/// Mã đang trỏ đúng thư mục này: đã liên kết, hoặc (thư mục có sẵn) dò được từ `project.yaml`.
fn registered(c: &Connection, cfg: &AppConfig, dir: &Path, fresh: bool) -> Result<Option<String>, AppError> {
    // Dòng cũ của thư mục đã bị xóa tay được dùng lại, nhưng nội dung mới không còn đáng tin.
    let sql = if fresh { "UPDATE linked_workspaces SET ignore_manifest = 1 WHERE dir = ?1 RETURNING id" }
        else { "SELECT id FROM linked_workspaces WHERE dir = ?1" };
    let row = c.query_row(sql, [dir.to_string_lossy()], |r| r.get(0)).optional().map_err(rooms::err)?;
    if row.is_some() || fresh {
        return Ok(row);
    }
    let found = crate::workspace::discovery::discover_with_linked(&cfg.workspace_root, &linked_ws::list(c)?)?;
    let real = std::fs::canonicalize(dir).ok();
    Ok(found.into_iter().find(|p| p.kind != "root" && std::fs::canonicalize(&p.dir).ok() == real).map(|p| p.id))
}

/// `origin` của thư mục đã có; `None` nếu không phải kho git.
async fn origin_of(dir: &Path) -> Option<String> {
    if !dir.join(".git").exists() { return None; }
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir).args(["config", "--local", "--get", "remote.origin.url"]).stdin(Stdio::null()).kill_on_drop(true);
    let out = tokio::time::timeout(Duration::from_secs(10), cmd.output()).await.ok()?.ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
