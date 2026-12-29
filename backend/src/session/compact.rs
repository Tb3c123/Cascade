//! Nén ngữ cảnh tại chỗ: chạy `/compact` trên đúng phiên CLI của thread, không đổi thread, worktree hay mã phiên.
//! Đã thử thật 22/12: claude 2.1.355 nén và giữ `session_id`; codex 0.179 coi `/compact` là tin nhắn thường.

use crate::auth::middleware::AuthSession;
use crate::db::{cli_session_repo as sessions, thread_repo::{self, ThreadRow}};
use crate::error::AppError;
use crate::orchestrator::{context_bridge, settings::{load_settings, OrchestratorSettings}};
use crate::runner::{build_command, RunSpec};
use crate::session::{header, store};
use crate::state::AppState;
use axum::{extract::{Path, State}, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::process::Command;

/// Phiên vài trăm nghìn token có thể mất vài phút để tóm tắt.
const LIMIT: Duration = Duration::from_secs(600);

#[derive(Deserialize)]
pub struct CompactReq { pub cli: String }

/// `None` = nén được; còn lại là lý do không hỗ trợ để hiện cho người dùng.
pub fn unsupported(cli: &str) -> Option<&'static str> {
    match cli {
        "claude" => None,
        "codex" => Some("codex exec chưa có lệnh nén: /compact bị coi là tin nhắn thường"),
        "agy" => Some("agy chưa có cờ nén ngữ cảnh headless"),
        _ => Some("CLI không hợp lệ"),
    }
}

pub async fn compact_thread(
    State(st): State<AppState>, AuthSession(_): AuthSession, Path(id): Path<String>, Json(req): Json<CompactReq>,
) -> Result<Json<Value>, AppError> {
    if let Some(why) = unsupported(&req.cli) {
        return Err(AppError::BadRequest(format!("Không nén được: {why}.")));
    }
    // Tách khỏi request: đóng tab giữa chừng thì việc nén vẫn chạy hết và khóa vẫn được giữ.
    tokio::spawn(run(st, id, req.cli)).await.map_err(|e| AppError::Internal(format!("nén ngữ cảnh: {e}")))?.map(Json)
}

async fn run(st: AppState, id: String, cli: String) -> Result<Value, AppError> {
    let _ticket = st.rollovers.acquire(&id)?;
    let (tid, name) = (id.clone(), cli.clone());
    let (thread, native_id, before, settings) = st.db.run(move |conn| {
        let thread = thread_repo::get_thread(conn, &tid)?.ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        let row = sessions::list_cli_sessions(conn, &tid)?.into_iter().find(|s| s.cli == name)
            .ok_or_else(|| AppError::BadRequest(format!("Hội thoại này chưa có phiên {name} để nén.")))?;
        if sessions::has_active_run(conn, &tid)? {
            return Err(AppError::Conflict("Phiên đang có lượt chạy, hãy đợi hoặc bấm Stop.".into()));
        }
        crate::worktree::state::ensure_ready(conn, &tid)?;
        Ok((thread, row.native_id, row.ctx_tokens, load_settings(conn)?))
    }).await?;
    let tokens = parse(&spawn(&st, &thread, &cli, &native_id, &settings).await?, &native_id)?;
    st.db.run({
        let cli = cli.clone();
        move |conn| store::record_context_size(conn, &id, &cli, tokens)
    }).await?;
    let message = match (before, tokens) {
        (Some(a), Some(b)) => format!("Đã nén ngữ cảnh {cli}: {} → {} token.", short(a), short(b)),
        _ => format!("Đã nén ngữ cảnh {cli}."),
    };
    Ok(json!({ "cli": cli, "compacted": true, "ctx_tokens": tokens, "message": message }))
}

/// Cùng model, quyền, MCP và system prompt như lượt thường để dùng lại được cache của phiên.
async fn spawn(st: &AppState, t: &ThreadRow, cli: &str, native_id: &str, cfg: &OrchestratorSettings) -> Result<String, AppError> {
    let tier = cfg.tier_map.get(&t.preferred_tier).and_then(|m| m.get(cli)).map(|x| x.model.clone());
    let own = Some(t.preferred_model.clone()).filter(|m| t.preferred_cli == cli && !m.trim().is_empty());
    let mut spec = RunSpec {
        thread_id: t.id.clone(), workspace_id: t.workspace_id.clone(), cli: cli.into(),
        model: own.or(tier).unwrap_or_default(), effort: t.preferred_effort.clone(),
        execution_mode: t.execution_mode.clone(), cwd: PathBuf::from(t.workspace_path.as_deref().unwrap_or("/tmp")),
        attach_shared_dir: t.workspace_id.is_some(), native_session_id: Some(native_id.into()),
        thread_title: t.title.clone(), prompt: format!("{}\n/compact", header::build(t, &st.config, cli)),
        ephemeral: false, bwrap_ready: st.bwrap_ready, dispatch_depth: 0, internal_token: st.internal_token.clone(),
        run_id: format!("compact_{}", t.id), message_id: String::new(), strict_read_only: false,
    };
    spec.restrict(t.is_remote_run);
    let (bin, mut args) = build_command(&st.config, &spec)?;
    let mut cmd = Command::new(&bin);
    let _mcp = context_bridge::prepare_mcp_and_env(&st.config, &spec, &mut cmd, &mut args);
    cmd.args(&args).current_dir(&spec.cwd).stdin(Stdio::null()).kill_on_drop(true);
    crate::cli_auth::api_key::apply_env(&st.config, cli, &mut cmd);
    if spec.execution_mode == "turbo" { cmd.env("IS_SANDBOX", "1"); }
    let out = tokio::time::timeout(LIMIT, cmd.output()).await
        .map_err(|_| AppError::Conflict(format!("{cli} nén quá 10 phút nên đã dừng.")))?
        .map_err(|e| AppError::Internal(format!("Không chạy được {cli}: {e}")))?;
    Ok(format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

/// Chỉ coi là xong khi claude báo mốc nén trên đúng phiên. Trả số token sau nén nếu có.
fn parse(output: &str, native_id: &str) -> Result<Option<i64>, AppError> {
    let mut why = None;
    for v in output.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        if v["subtype"] == "compact_boundary" && v["session_id"] == native_id {
            return Ok(v.pointer("/compact_metadata/post_tokens").and_then(Value::as_i64).filter(|n| *n > 0));
        }
        let text = v["compact_error"].as_str().or_else(|| v["result"].as_str().filter(|_| v["is_error"] == true));
        why = why.or(text.map(str::to_string));
    }
    let why = why.or_else(|| output.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('{')).map(str::to_string));
    Err(match why {
        Some(w) if w.contains("Not enough messages") => AppError::BadRequest("Hội thoại còn quá ngắn, chưa có gì để nén.".into()),
        Some(w) => AppError::Conflict(format!("claude không nén được: {}", w.chars().take(300).collect::<String>())),
        None => AppError::Conflict("claude không báo kết quả nén.".into()),
    })
}

fn short(n: i64) -> String { if n < 1000 { n.to_string() } else { format!("{}k", (n + 500) / 1000) } }
