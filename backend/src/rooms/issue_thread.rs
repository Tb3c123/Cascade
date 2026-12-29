//! "1 Issue = 1 chat": luồng chung cho cả 4 đường chạy Issue, tái dùng chat của khóa hoặc tạo mới.
use crate::api::thread_create::{create_row, validate_cli_pref, validate_mode, CreateThreadReq};
use crate::auth::unix_now;
use crate::db::cli_session_repo::has_active_run;
use crate::db::rooms::{issue_threads as it, members, messages, work};
use crate::db::thread_repo::{self, ThreadRow};
use crate::error::AppError;
use crate::state::AppState;
use crate::workspace::{catalog, resolve_workspace_cwd_with_linked, roles};
use std::path::{Path, PathBuf};

/// Phần khóa do nơi gọi biết; `workspace_id` và `is_remote_run` lấy theo yêu cầu tạo chat.
#[derive(Clone, Debug, Default)]
pub struct Scope {
    /// Rỗng = phòng do máy này làm Host.
    pub host_url: String,
    pub room_id: String,
    pub issue_id: String,
    pub agent_id: String,
}

struct Target {
    key: it::IssueThreadKey,
    /// Thư mục dự án; `None` = chat tự do (sandbox riêng từng chat).
    cwd: Option<PathBuf>,
}

fn busy_error() -> AppError {
    AppError::Conflict("Phiên của Issue này đang bận chạy lượt khác.".into())
}

async fn target(st: &AppState, s: &Scope, workspace_id: Option<&str>, remote: bool) -> Result<Target, AppError> {
    let (ws, cwd) = match workspace_id.map(str::trim).filter(|w| !w.is_empty() && *w != "sandbox") {
        Some(id) => {
            let linked = st.db.run(crate::storage::linked_ws::list).await?;
            let (ws, cwd) = resolve_workspace_cwd_with_linked(&st.config, &linked, Some(id), "issue")?;
            (ws.unwrap_or_default(), Some(cwd))
        }
        None => (String::new(), None),
    };
    let key = it::IssueThreadKey {
        host_url: s.host_url.clone(), room_id: s.room_id.clone(), issue_id: s.issue_id.clone(),
        workspace_id: ws, agent_id: s.agent_id.clone(), is_remote_run: remote,
    };
    Ok(Target { key, cwd })
}

fn same_dir(a: &str, b: &Path) -> bool {
    Path::new(a).canonicalize().is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b))
}

/// Chat hiện hành còn dùng được (đúng quyền, đúng dự án, worktree còn); đang bận thì 409.
async fn reusable(st: &AppState, t: &Target) -> Result<Option<ThreadRow>, AppError> {
    let key = t.key.clone();
    let found = st.db.run(move |c| {
        let Some(row) = it::find_current(c, &key)? else { return Ok(None) };
        let Some(thread) = thread_repo::get_thread(c, &row.thread_id)? else { return Ok(None) };
        let busy = has_active_run(c, &thread.id)?;
        Ok(Some((crate::worktree::store::get(c, &thread.id)?, thread, busy)))
    }).await?;
    let Some((wt, thread, busy)) = found else { return Ok(None) };
    let path = thread.workspace_path.as_deref().unwrap_or("");
    let on_disk = match (&wt, &t.cwd) {
        (Some(w), Some(cwd)) => Path::new(&w.path).join(".git").exists() && cwd.join(".git").exists() && same_dir(&w.repo_path, cwd),
        // Dự án nay đã là kho git mà chat cũ không có worktree: tạo chat mới để được cô lập.
        (None, Some(cwd)) => !cwd.join(".git").exists() && same_dir(path, cwd),
        (None, None) => Path::new(path).is_dir(),
        (Some(_), None) => false,
    };
    if !on_disk || thread.is_remote_run != t.key.is_remote_run {
        return Ok(None);
    }
    // Đang nén hoặc tạo chat mới cũng tính là bận.
    if busy || st.rollovers.acquire(&thread.id).is_err() {
        return Err(busy_error());
    }
    Ok(Some(thread))
}

/// Gọi TRƯỚC khi giữ việc trên Host, để chat bận không làm mất lượt.
pub async fn ensure_idle(st: &AppState, s: &Scope, workspace_id: Option<&str>, remote: bool) -> Result<(), AppError> {
    let t = target(st, s, workspace_id, remote).await?;
    reusable(st, &t).await.map(drop)
}

/// Như `ensure_idle` cho Host tự nhận: chữ do máy khác viết thì lượt bị hạn chế (khóa khác).
pub async fn ensure_idle_host(st: &AppState, room_id: &str, issue_id: &str, workspace_id: Option<&str>) -> Result<(), AppError> {
    let (rid, iid) = (room_id.to_string(), issue_id.to_string());
    let remote = st.db.run(move |c| {
        let host = members::find_host(c, &rid)?.ok_or_else(|| AppError::NotFound("Không tìm thấy phòng.".into()))?;
        let external = work::get(c, &rid, &iid)?.external_content;
        Ok(external || messages::comments(c, &rid, &iid)?.iter().any(|m| m.member_id != host.id))
    }).await?;
    let s = Scope { room_id: room_id.into(), issue_id: issue_id.into(), ..Scope::default() };
    ensure_idle(st, &s, workspace_id, remote).await
}

/// Ghi đè quyền và lựa chọn CLI của lượt mới, không giữ lại của lượt trước (vd `turbo` → `plan`).
async fn apply(st: &AppState, mut thread: ThreadRow, req: CreateThreadReq) -> Result<ThreadRow, AppError> {
    thread.execution_mode = req.execution_mode.unwrap_or_else(|| "auto".into());
    thread.preferred_cli = req.preferred_cli.unwrap_or_else(|| "auto".into());
    thread.preferred_tier = req.preferred_tier.unwrap_or_else(|| "balanced".into());
    validate_mode(&thread.execution_mode)?;
    validate_cli_pref(&thread.preferred_cli, &thread.preferred_tier)?;
    thread.agent_role = match req.agent_role {
        Some(role) => role,
        None => {
            let linked = st.db.run(crate::storage::linked_ws::list).await?;
            let all = roles::list_roles_with_linked(&st.config, &linked, thread.workspace_id.as_deref())?;
            all.first().map(|r| r.id.clone()).unwrap_or_else(|| "free".into())
        }
    };
    let cat = crate::skills::selectable(&st.config)?;
    thread.skills = catalog::validate_skills(&req.skills.unwrap_or_default(), &cat)?;
    (thread.preferred_model, thread.preferred_effort) = (String::new(), String::new());
    thread.updated_at = unix_now();
    let row = thread.clone();
    st.db.run(move |c| thread_repo::update_thread(c, &row)).await?;
    Ok(thread)
}

pub async fn resolve_or_create(st: &AppState, s: &Scope, req: CreateThreadReq) -> Result<ThreadRow, AppError> {
    let t = target(st, s, req.workspace_id.as_deref(), req.is_remote_run).await?;
    let thread = match reusable(st, &t).await? {
        Some(old) => apply(st, old, req).await?,
        None => {
            // Tên nhánh worktree đã mang đuôi mã chat nên không trùng nhánh của khóa khác.
            let new = create_row(st, req).await?;
            let (id, key) = (new.id.clone(), t.key.clone());
            st.db.run(move |c| it::bind_current(c, &id, &key, unix_now())).await?;
            new
        }
    };
    // Phòng Member: vừa giữ được việc nghĩa là Issue đã mở lại. Phòng Host do `work::update` lo.
    if !t.key.host_url.is_empty() {
        let k = t.key;
        st.db.run(move |c| it::set_done_at(c, &k.host_url, &k.room_id, &k.issue_id, None)).await?;
    }
    Ok(thread)
}
