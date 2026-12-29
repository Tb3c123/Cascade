//! Nén ngữ cảnh tại chỗ: chạy `/compact` trên đúng phiên CLI của thread, không đổi thread, worktree hay mã phiên.
//! Đã thử thật 22/12: claude 2.1.355 nén và giữ `session_id`; codex 0.179 coi `/compact` là tin nhắn thường.

use crate::auth::middleware::AuthSession;
use crate::db::{cli_session_repo as sessions, thread_repo, usage_repo};
use crate::error::AppError;
use crate::orchestrator::settings::load_settings;
use crate::session::{resume::{self, Target}, store};
use crate::state::AppState;
use axum::{extract::{Path, State}, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;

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
    let (thread, native_id, before, model) = st.db.run(move |conn| {
        let thread = thread_repo::get_thread(conn, &tid)?.ok_or_else(|| AppError::NotFound("Không tìm thấy Thread.".into()))?;
        let row = sessions::list_cli_sessions(conn, &tid)?.into_iter().find(|s| s.cli == name)
            .ok_or_else(|| AppError::BadRequest(format!("Hội thoại này chưa có phiên {name} để nén.")))?;
        if sessions::has_active_run(conn, &tid)? {
            return Err(AppError::Conflict("Phiên đang có lượt chạy, hãy đợi hoặc bấm Stop.".into()));
        }
        crate::worktree::state::ensure_ready(conn, &tid)?;
        let model = resume::model_of(&thread, &load_settings(conn)?, &name, usage_repo::latest_models(conn, &tid)?.get(&name));
        Ok((thread, row.native_id, row.ctx_tokens, model))
    }).await?;
    let tokens = parse(&spawn(&st, Target { thread: &thread, cli: &cli, native_id: &native_id, model }).await?, &native_id)?;
    st.db.run({
        let (id, cli) = (id.clone(), cli.clone());
        move |conn| store::record_context_size(conn, &id, &cli, tokens)
    }).await?;
    st.inspector.forget(&id, &cli);
    let message = match (before, tokens) {
        (Some(a), Some(b)) => format!("Đã nén ngữ cảnh {cli}: {} → {} token.", short(a), short(b)),
        _ => format!("Đã nén ngữ cảnh {cli}."),
    };
    Ok(json!({ "cli": cli, "compacted": true, "ctx_tokens": tokens, "message": message }))
}

async fn spawn(st: &AppState, target: Target<'_>) -> Result<String, AppError> {
    let (cli, run_id) = (target.cli, format!("compact_{}", target.thread.id));
    let spec = resume::spec(st, target, "/compact", run_id);
    let (mut cmd, _mcp) = resume::command(&st.config, &spec, |_| {})?;
    let out = tokio::time::timeout(LIMIT, cmd.kill_on_drop(true).output()).await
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
