//! Multi-CLI non-interactive runner adapters (agy, claude, codex) & SSE hub.

mod activity;
pub mod agy;
pub mod agy_project;
mod cancel;
pub mod claude;
mod claude_parse;
pub mod codex;
pub mod process;
mod process_kill;
mod process_sink;
pub mod question;
pub mod stop_wait;
pub mod stream;
pub mod workers;

pub use activity::{Activity, RunInfo};

use crate::config::AppConfig;
use crate::error::AppError;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct RunSpec {
    pub thread_id: String,
    pub workspace_id: Option<String>,
    pub cli: String,
    pub model: String,
    pub effort: String,
    pub execution_mode: String,
    pub cwd: PathBuf,
    pub attach_shared_dir: bool,
    pub native_session_id: Option<String>,
    pub thread_title: String,
    pub prompt: String,
    pub ephemeral: bool,
    pub bwrap_ready: bool,
    pub dispatch_depth: u32,
    pub internal_token: String,
    pub run_id: String,
    pub message_id: String,
    /// Lượt tự động khi đi vắng: chỉ `claude`, chỉ đọc cứng, không hook/MCP của dự án.
    pub strict_read_only: bool,
}

impl RunSpec {
    /// Run từ máy khác (Zero-RCE): bỏ `shared`, bỏ token nội bộ và chặn giao việc lồng nhau.
    pub fn restrict(&mut self, remote: bool) {
        if remote {
            self.attach_shared_dir = false;
            self.internal_token = String::new();
            self.dispatch_depth = 1;
        }
    }

    /// Phiên lưu được nhưng không có token: chỉ có thể là Run từ máy khác.
    pub fn is_restricted(&self) -> bool {
        !self.ephemeral && self.dispatch_depth >= 1 && self.internal_token.is_empty() && !self.attach_shared_dir
    }
}

#[derive(Clone, Debug)]
pub enum CliEvent {
    SessionId(String),
    DeltaText(String),
    FallbackText(String),
    Thinking(String),
    Question(question::QuestionPrompt),
    Tool { tool_id: String, name: String, phase: String, summary: String },
    Usage { in_tok: i64, out_tok: i64, cost_micro_usd: i64 },
    /// Ngữ cảnh (token) model vừa đọc ở một lần gọi.
    Context(i64),
    RateLimited { retry_after: u64, detail: String },
    ErrorText(String),
}

/// Thư mục ngoài dự án mà cả ba CLI đều được dùng: `shared` và ngữ cảnh của workspace.
pub fn context_dirs(config: &AppConfig, spec: &RunSpec) -> Vec<String> {
    if !spec.attach_shared_dir { return vec![]; }
    let ws = config.data_dir.join("workspaces").join(spec.workspace_id.as_deref().unwrap_or("sandbox"));
    let mut dirs: Vec<String> = [config.shared_dir.clone(), ws].iter().filter(|d| d.is_dir()).map(|d| d.to_string_lossy().into_owned()).collect();
    dirs.extend(crate::worktree::git::main_ai_dir(&spec.cwd));
    dirs
}

/// Skill tùy chỉnh đang bật: tách khỏi `context_dirs` để codex không đưa vào `writable_roots`.
pub fn skill_dirs(config: &AppConfig, spec: &RunSpec) -> Vec<String> {
    crate::skills::active::run_dirs(config, spec)
}

pub fn build_command(config: &AppConfig, spec: &RunSpec) -> Result<(String, Vec<String>), AppError> {
    // Chốt cuối: không đường nào được spawn agy cho lượt remote.
    if spec.is_restricted() && spec.cli == "agy" {
        return Err(crate::orchestrator::remote_gate::refusal());
    }
    if spec.strict_read_only && spec.cli != "claude" {
        return Err(AppError::BadRequest("Lượt chỉ đọc chỉ chạy được bằng claude.".into()));
    }
    match spec.cli.as_str() {
        "agy" => Ok((config.agy_bin.clone(), agy::build_args(config, spec))),
        "claude" => Ok((config.claude_bin.clone(), claude::build_args(config, spec))),
        "codex" => Ok((config.codex_bin.clone(), codex::build_args(config, spec)?)),
        other => Err(AppError::BadRequest(format!("CLI không hợp lệ: {other}"))),
    }
}

pub fn parse_line(cli: &str, line: &str) -> Vec<CliEvent> {
    match cli {
        "agy" => agy::parse_line(line),
        "claude" => claude::parse_line(line),
        "codex" => codex::parse_line(line),
        _ => vec![],
    }
}

pub fn is_side_effect_tool(name: &str) -> bool {
    let lower = name.to_lowercase();
    matches!(
        lower.as_str(),
        "edit" | "write" | "bash" | "notebookedit" | "file_change" | "command_execution"
            | "write_to_file" | "replace_file_content" | "multi_replace_file_content" | "run_command"
    )
}

pub fn looks_rate_limited(text: &str) -> bool {
    let low = text.to_lowercase();
    low.contains("http 429") || low.contains("status 429") || low.contains("error 429")
        || low.contains("429 too many") || low.contains("rate limit") || low.contains("rate_limit")
        || low.contains("resource_exhausted") || low.contains("too many requests")
}
