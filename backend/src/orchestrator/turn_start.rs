//! Mở một lượt chạy trên thread: chọn CLI, lưu tin nhắn, chạy nền. Dùng chung cho khung chat và lịch chạy.
use crate::auth::{random_hex, unix_now};
use crate::db::{run_repo, settings_repo, thread_repo};
use crate::error::AppError;
use crate::orchestrator::failover::{spawn_turn, TurnJob};
use crate::orchestrator::remote_gate;
use crate::orchestrator::router::{plan_route, RouteRequest};
use crate::orchestrator::settings::load_settings;
use crate::roles::{mention, resolve, worker};
use crate::runner::stream::RunChannel;
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Default, Deserialize, Serialize)]
pub struct TurnReq {
    pub content: String,
    pub cli: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub tier: Option<String>,
    pub auto_failover: Option<bool>,
    pub attachment_ids: Option<Vec<String>>,
    /// Chỉ lịch chạy đặt: ép chế độ của lịch và chọn model theo tier thay vì model ghim ở thread.
    #[serde(skip)]
    pub scheduled_mode: Option<String>,
    /// Chỉ mã máy chủ đặt: lượt tự động chỉ đọc, ép `claude`, không failover, không khối ngữ cảnh.
    #[serde(skip)]
    pub strict_read_only: bool,
}

#[derive(Serialize)]
pub struct StartedTurn {
    pub run_id: String,
    pub message_id: String,
    /// `seq` thật của hai tin vừa ghi, để giao diện Revert đúng tin.
    pub user_seq: i64,
    pub assistant_seq: i64,
    pub cli: String,
    pub model: String,
    pub effort: String,
    #[serde(skip)]
    pub ch: Arc<RunChannel>,
}

fn filled(s: &str) -> Option<&str> {
    (!s.trim().is_empty()).then_some(s)
}

pub async fn start_turn(st: AppState, id: String, req: TurnReq) -> Result<StartedTurn, AppError> {
    let content = req.content.trim().to_string();
    if content.is_empty() {
        return Err(AppError::BadRequest("Nội dung tin nhắn không được trống.".into()));
    }
    let tid = id.clone();
    let (mut thread, mut settings) = st.db.run(move |conn| {
        let t = thread_repo::get_thread(conn, &tid)?
            .ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        let s = load_settings(conn)?;
        Ok((t, s))
    }).await?;
    let pinned = req.scheduled_mode.is_none();
    if let Some(mode) = req.scheduled_mode { thread.execution_mode = mode; }
    if thread.execution_mode == "request" {
        return Err(AppError::NotImplemented("Chế độ request 2 chiều chưa mở ở MVP.".into()));
    }
    // `@vai` đầu tin: vai đó quyết định quyền, CLI và tier cho riêng lượt này (không ghi DB).
    let direct = (!req.strict_read_only && !thread.is_remote_run).then(|| {
        let roles = resolve::list(&st.config, thread.workspace_id.as_deref().unwrap_or(""), &settings.role_routes);
        mention::parse_leading_mention(&content, &roles).cloned()
    }).flatten();
    thread.execution_mode = worker::effective_mode(direct.as_ref(), std::mem::take(&mut thread.execution_mode));
    let role_key = direct.as_ref().map_or_else(|| thread.agent_role.clone(), |r| r.id.clone());
    let role_cli = direct.as_ref().filter(|r| r.def.cli != "auto" && req.cli.as_deref().is_none_or(|c| c == "auto"));
    if let Some(r) = role_cli { settings = resolve::prefer(&settings, &r.id, None, &r.def.cli, &r.def.tier); }
    let quotas = st.quota.get_all(&st.db, &st.config, false).await.unwrap_or_default();
    let strict = req.strict_read_only;
    let req_cli = if strict { "claude" } else if role_cli.is_some() { "auto" } else { req.cli.as_deref().unwrap_or(&thread.preferred_cli) };
    let req_tier = match &direct {
        Some(r) => req.tier.as_deref().and_then(filled).unwrap_or(&r.def.tier),
        None => req.tier.as_deref().unwrap_or(&thread.preferred_tier),
    };
    if !matches!(req_cli, "auto" | "agy" | "claude" | "codex") {
        return Err(AppError::BadRequest(format!("CLI không hợp lệ: {req_cli}")));
    }
    let req_model = req.model.as_deref().and_then(filled).or(filled(&thread.preferred_model).filter(|_| pinned));
    let req_effort = req.effort.as_deref().and_then(filled).or(filled(&thread.preferred_effort).filter(|_| pinned));
    let routed = plan_route(&settings, &quotas, &RouteRequest {
        cli: req_cli, model: req_model, effort: req_effort,
        tier: req_tier, agent_role: &role_key,
        auto_failover: !strict && req.auto_failover.unwrap_or(true), now: unix_now(), task_group: None,
    });
    let mut routed = remote_gate::drop_agy(thread.is_remote_run, req_cli, routed)?;
    if strict { routed.retain(|c| c.cli == "claude"); }
    let candidates = crate::cli_auth::keep_logged_in(&st.config, req_cli, routed).await?;
    let first = candidates.first().cloned().ok_or_else(|| AppError::TooManyRequests {
        retry_after: 60, message: "Tất cả CLI đều đang trong thời gian chờ cooldown.".into(),
    })?;
    let run_id = format!("run_{}", random_hex::<8>()?);
    let (tid, rid, c_save, cli_first) = (id.clone(), run_id.clone(), content.clone(), first.cli.clone());
    let att_ids = req.attachment_ids.unwrap_or_default();
    let _ticket = st.rollovers.acquire(&id)?; // không gửi chen vào lúc đang nén
    let (msg_id, user_seq, asst_seq, atts) = st.db.run(move |conn| {
        let (user_seq, msg_id, asst_seq) = run_repo::begin_turn(conn, &tid, &rid, &c_save, &cli_first, unix_now())?;
        let atts = if att_ids.is_empty() { Vec::new() } else {
            settings_repo::link_attachments(conn, &tid, user_seq, &att_ids)?
        };
        crate::worktree::state::clear_pending(conn, &tid)?; // lượt đã mở thì tin chờ (nếu có) hết hiệu lực
        Ok((msg_id, user_seq, asst_seq, atts))
    }).await?;
    let user_prompt = content + &settings_repo::format_attachment_prompt(&st.config.attachments_dir(), &atts);
    let ch = st.runs.create(&run_id, &id);
    let started = StartedTurn {
        run_id: run_id.clone(), message_id: msg_id.clone(), user_seq, assistant_seq: asst_seq,
        cli: first.cli, model: first.model, effort: first.effort, ch: Arc::clone(&ch),
    };
    spawn_turn(st, TurnJob {
        thread, run_id, msg_id, asst_seq, user_prompt, candidates, guard_cfg: settings.context_guard, ch, strict_read_only: strict, direct_role: direct,
    });
    Ok(started)
}
