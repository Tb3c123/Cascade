//! Việc clone chạy nền: giữ chỗ thư mục đích, clone vào thư mục tạm, đổi tên rồi liên kết.
use super::{git, origin_of, Bind, Job};
pub use super::JobView;
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::protect;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Notify;

const TMP_PREFIX: &str = ".cascade-clone-";

pub struct Plan {
    pub bind: Bind,
    pub name: String,
    pub slug: String,
    pub repo: git::RepoUrl,
    pub branch: Option<String>,
    pub link_existing: bool,
    pub use_login: bool,
}

pub enum Start {
    Job(String),
    /// Thư mục đã có đúng kho này; người dùng phải chọn liên kết.
    Existing(PathBuf),
}

pub async fn start(st: &AppState, plan: Plan) -> Result<Start, AppError> {
    let root = fs::canonicalize(&st.config.workspace_root).map_err(|_| AppError::BadRequest("Không tìm thấy thư mục Workspace.".into()))?;
    let target = root.join(&plan.slug);
    if protect::is_oracle_path(&target) {
        return Err(AppError::BadRequest("Thư mục đích không được phép dùng.".into()));
    }
    let taken = crate::workspace::all_projects(st).await?.into_iter()
        .any(|p| p.id.eq_ignore_ascii_case(&plan.slug) && fs::canonicalize(&p.dir).ok() != fs::canonicalize(&target).ok());
    if taken {
        return Err(AppError::BadRequest("Tên này đã thuộc một dự án khác, hãy đặt tên khác.".into()));
    }
    let job_id = crate::api::rooms::input::new_id("cl")?;
    let cancel = Arc::new(Notify::new());
    let job = Job {
        target: target.clone(), cancel: cancel.clone(),
        view: JobView { job_id: job_id.clone(), status: "running", ..Default::default() },
    };
    let reserved = {
        let jobs = st.clones.lock();
        if let Some(j) = jobs.values().find(|j| j.target == target && j.view.status == "running") {
            return Ok(Start::Job(j.view.job_id.clone()));
        }
        match fs::create_dir(&target) {
            Ok(()) => true,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => false,
            Err(_) => return Err(AppError::Internal("Không tạo được thư mục đích.".into())),
        }
    };
    if !reserved {
        let same = origin_of(&target).await.is_some_and(|o| repo_key(&o) == repo_key(&plan.repo.url));
        if !same {
            return Err(AppError::BadRequest("Thư mục cùng tên đã tồn tại và không phải kho này. Hãy đặt tên khác.".into()));
        }
        if !plan.link_existing { return Ok(Start::Existing(target)); }
    }
    st.clones.lock().insert(job_id.clone(), job);
    let (st, id) = (st.clone(), job_id.clone());
    tokio::spawn(async move {
        let fetched = if reserved { fetch(&st, &id, &plan, &target, &cancel).await } else { Ok(true) };
        let done = match fetched {
            Ok(true) => link(&st, plan, target, reserved).await.map(Some),
            Ok(false) => Ok(None),
            Err(e) => Err(e),
        };
        let mut jobs = st.clones.lock();
        let Some(job) = jobs.get_mut(&id) else { return };
        match done {
            Ok(Some((ws, configs))) => {
                job.view = JobView { status: "done", workspace_id: Some(ws), default_plan: !configs.is_empty(), agent_configs: configs, ..job.view.clone() }
            }
            Ok(None) => job.view.status = "cancelled",
            Err(e) => (job.view.status, job.view.error) = ("error", Some(e)),
        }
    });
    Ok(Start::Job(job_id))
}

fn repo_key(url: &str) -> String { crate::rooms::git_target::repo_key(url) }

async fn fetch(st: &AppState, id: &str, plan: &Plan, target: &Path, cancel: &Notify) -> Result<bool, String> {
    let tmp = target.with_file_name(format!("{TMP_PREFIX}{id}"));
    let made = fs::create_dir(&tmp).and_then(|()| fs::write(tmp.join("target"), &plan.slug));
    let mut done = match made {
        Ok(()) => git::clone(&st.config, &plan.repo, &tmp.join("repo"), plan.branch.as_deref(), plan.use_login, cancel).await,
        Err(_) => Err("Không tạo được thư mục tạm.".to_string()),
    };
    if matches!(done, Ok(true)) {
        // Unix đổi tên đè được lên thư mục rỗng; Windows phải bỏ chỗ giữ trước.
        if cfg!(windows) { let _ = fs::remove_dir(target); }
        if fs::rename(tmp.join("repo"), target).is_err() {
            done = Err("Thư mục đích không còn trống nên không ghi đè.".to_string());
        }
    }
    remove_tmp(&tmp);
    if !matches!(done, Ok(true)) { let _ = fs::remove_dir(target); }
    done
}

async fn link(st: &AppState, plan: Plan, target: PathBuf, fresh: bool) -> Result<(String, Vec<String>), String> {
    let configs = super::scan_configs(&target);
    let cfg = st.config.clone();
    let linked = st.db.run(move |c| super::link(c, &cfg, &plan.bind, &plan.name, &plan.slug, &target, fresh)).await;
    linked.map(|id| (id, configs)).map_err(|e| format!("Mã nguồn đã nằm trong thư mục đích nhưng chưa liên kết được: {e}"))
}

fn remove_tmp(dir: &Path) {
    let prefixed = dir.file_name().is_some_and(|n| n.to_string_lossy().starts_with(TMP_PREFIX));
    if prefixed && dir.symlink_metadata().is_ok_and(|m| m.is_dir()) && !protect::is_oracle_path(dir) {
        let _ = fs::remove_dir_all(dir);
    }
}

/// Gọi lúc khởi động: dọn thư mục tạm của lần chạy trước và trả lại chỗ giữ còn rỗng.
pub fn cleanup_leftovers(root: &Path) {
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        if !entry.file_name().to_string_lossy().starts_with(TMP_PREFIX) { continue; }
        let dir = entry.path();
        if let Ok(slug) = fs::read_to_string(dir.join("target")) {
            let target = root.join(&slug);
            if !slug.is_empty() && !slug.contains(['/', '\\', '.']) && !protect::is_oracle_path(&target) {
                let _ = fs::remove_dir(target);
            }
        }
        remove_tmp(&dir);
    }
}
