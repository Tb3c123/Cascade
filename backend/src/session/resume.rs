//! Chạy một lệnh gạch chéo của CLI (`/compact`, `/context`) trên phiên có sẵn, ngoài lượt chat.
//! Cùng model, quyền, MCP và system prompt như lượt thường để dùng lại được cache của phiên.

use crate::config::AppConfig;
use crate::db::thread_repo::ThreadRow;
use crate::error::AppError;
use crate::orchestrator::context_bridge::{prepare_mcp_and_env, McpTempGuard};
use crate::orchestrator::settings::OrchestratorSettings;
use crate::runner::{build_command, RunSpec};
use crate::session::header;
use crate::state::AppState;
use std::{path::PathBuf, process::Stdio};
use tokio::process::Command;

/// Model phiên này đang dùng: `latest` là model của lượt gần nhất (`usage_repo::latest_models`),
/// chưa có thì theo lựa chọn của chat, rồi tới tier.
pub fn model_of(t: &ThreadRow, cfg: &OrchestratorSettings, cli: &str, latest: Option<&String>) -> String {
    let tier = || cfg.tier_map.get(&t.preferred_tier).and_then(|m| m.get(cli)).map(|x| x.model.clone());
    let own = || Some(t.preferred_model.clone()).filter(|m| t.preferred_cli == cli && !m.trim().is_empty());
    latest.cloned().or_else(own).or_else(tier).unwrap_or_default()
}

/// Phiên CLI cần chạy lệnh trên đó.
pub struct Target<'a> { pub thread: &'a ThreadRow, pub cli: &'a str, pub native_id: &'a str, pub model: String }

pub fn spec(st: &AppState, target: Target<'_>, slash: &str, run_id: String) -> RunSpec {
    let Target { thread: t, cli, native_id, model } = target;
    let mut spec = RunSpec {
        thread_id: t.id.clone(), workspace_id: t.workspace_id.clone(), cli: cli.into(), model, effort: t.preferred_effort.clone(),
        execution_mode: t.execution_mode.clone(), cwd: PathBuf::from(t.workspace_path.as_deref().unwrap_or("/tmp")),
        attach_shared_dir: t.workspace_id.is_some(), native_session_id: Some(native_id.into()),
        thread_title: t.title.clone(), prompt: format!("{}\n{slash}", header::build(t, &st.config, cli)),
        ephemeral: false, bwrap_ready: st.bwrap_ready, dispatch_depth: 0, internal_token: st.internal_token.clone(),
        run_id, message_id: String::new(), strict_read_only: false,
    };
    spec.restrict(t.is_remote_run);
    spec
}

/// Lệnh sẵn sàng chạy; giữ `McpTempGuard` tới khi tiến trình kết thúc. `tweak` sửa tham số trước khi gắn MCP.
pub fn command(config: &AppConfig, spec: &RunSpec, tweak: impl FnOnce(&mut Vec<String>)) -> Result<(Command, McpTempGuard), AppError> {
    let (bin, mut args) = build_command(config, spec)?;
    tweak(&mut args);
    let mut cmd = Command::new(&bin);
    let guard = prepare_mcp_and_env(config, spec, &mut cmd, &mut args);
    cmd.args(&args).current_dir(&spec.cwd).stdin(Stdio::null());
    crate::cli_auth::api_key::apply_env(config, &spec.cli, &mut cmd);
    if spec.execution_mode == "turbo" { cmd.env("IS_SANDBOX", "1"); }
    Ok((cmd, guard))
}
