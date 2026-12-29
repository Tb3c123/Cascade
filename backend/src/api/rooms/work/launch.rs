//! Tạo Thread cục bộ và lời giao việc cho một lượt Agent.
use crate::api::thread_create::CreateThreadReq;
use crate::db::rooms::work::agents::{Agent, Local};
use crate::db::rooms::work::Issue;
use crate::db::rooms::{Message, Room};
use crate::db::thread_repo::ThreadRow;
use crate::error::AppError;
use crate::rooms::issue_thread::{resolve_or_create, Scope};
use crate::state::AppState;

const PROMPT_COMMENTS: usize = 20;

pub struct Job {
    pub room: Room,
    pub issue: Issue,
    pub agent: Agent,
    pub local: Option<Local>,
    pub comments: Vec<Message>,
    pub note: String,
    /// Lời giao việc có chữ do máy khác viết.
    pub external: bool,
}

fn prompt(job: &Job, local: &Local) -> String {
    let (i, a) = (&job.issue, &job.agent);
    let mut out = format!("[Issue {}] {}\nBạn là {} (vai trò {}).\n", i.code, i.title, a.name, a.role);
    if !local.instructions.is_empty() {
        out.push_str(&format!("\n## Chỉ dẫn của Agent\n{}\n", local.instructions));
    }
    if !i.description.is_empty() {
        out.push_str(&format!("\n## Mô tả\n{}\n", i.description));
    }
    if !job.comments.is_empty() {
        out.push_str("\n## Trao đổi gần đây\n");
        for c in &job.comments[job.comments.len().saturating_sub(PROMPT_COMMENTS)..] {
            out.push_str(&format!("- {}: {}\n", c.sender_name, c.body));
        }
    }
    if !job.note.is_empty() {
        out.push_str(&format!("\n## Ghi chú bổ sung\n{}\n", job.note));
    }
    out.push_str(&format!(
        "\nLàm xong thì tóm tắt ngắn. Nếu có báo cáo, lưu tại .ai/REPORT-{}.html và nhắc đường dẫn đó.",
        i.code
    ));
    out
}

/// Dự án là kho git thì cho Agent làm trên worktree riêng.
pub(crate) async fn is_repo(st: &AppState, workspace_id: Option<&str>) -> Result<bool, AppError> {
    let Some(ws) = workspace_id.filter(|w| !w.is_empty() && *w != "sandbox" && *w != "__root__") else {
        return Ok(false);
    };
    let linked = st.db.run(crate::storage::linked_ws::list).await?;
    let (_, cwd) = crate::workspace::resolve_workspace_cwd_with_linked(&st.config, &linked, Some(ws), "team")?;
    Ok(cwd.join(".git").exists())
}

pub async fn prepare(st: &AppState, job: &Job) -> Result<(ThreadRow, String), AppError> {
    let local = job.local.clone().unwrap_or_else(|| Local { cli: job.agent.cli_label.clone(), ..Local::default() });
    let workspace_id = Some(local.workspace_id.clone())
        .filter(|w| !w.is_empty())
        .or_else(|| job.room.workspace_id.clone());
    let worktree = is_repo(st, workspace_id.as_deref()).await?;
    let title: String = format!("[{}] {}", job.issue.code, job.issue.title).chars().take(120).collect();
    let scope = Scope {
        room_id: job.room.id.clone(), issue_id: job.issue.id.clone(), agent_id: job.agent.id.clone(), ..Scope::default()
    };
    let thread = resolve_or_create(st, &scope, CreateThreadReq {
        title,
        workspace_id,
        execution_mode: Some(local.execution_mode.clone()),
        agent_role: Some(job.agent.role.clone()),
        skills: Some(local.skills.clone()),
        preferred_cli: Some(local.cli.clone()),
        preferred_tier: Some(local.tier.clone()),
        // Để trống model cho bộ định tuyến chọn theo tier của Agent.
        preferred_model: Some(String::new()),
        preferred_effort: Some(String::new()),
        worktree: Some(worktree),
        is_remote_run: job.external,
        kind: "team_issue".into(),
        base_branch: Some(job.room.git_base_branch.clone()),
        ..CreateThreadReq::default()
    })
    .await?;
    Ok((thread, prompt(job, &local)))
}
