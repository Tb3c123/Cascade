//! Claude Code (`claude`) non-interactive CLI builder; parser stream-json ở `claude_parse.rs`.

use crate::config::AppConfig;
use crate::runner::{context_dirs, skill_dirs, RunSpec};

pub use crate::runner::claude_parse::parse_line;

pub fn build_args(config: &AppConfig, spec: &RunSpec) -> Vec<String> {
    // Khối ngữ cảnh đi qua system prompt, không lẫn vào tin nhắn của người dùng.
    let (system, message) = crate::session::header::split(&spec.prompt);
    let mut args = vec![
        "-p".into(),
        message.to_string(),
        "--output-format".into(),
        "stream-json".into(),
        "--verbose".into(),
        "--include-partial-messages".into(),
    ];
    if let Some(s) = system { args.extend(["--append-system-prompt".into(), s.into()]); }
    // Chỉ đọc cứng: bộ cờ đã chạy thử thật; không `--add-dir`, chặn hook, MCP, web và mọi công cụ ghi.
    let mode = if spec.strict_read_only {
        args.extend([
            "--restricted", "--tools", "Read,Grep,Glob", "--setting-sources", "user",
            "--strict-mcp-config", "--mcp-config", r#"{"mcpServers":{}}"#, "--permission-mode", "plan",
        ].map(String::from));
        ""
    } else { spec.execution_mode.as_str() };
    match mode {
        "" => {}
        "plan" => args.extend([
            "--permission-mode".into(), "plan".into(),
            "--disallowedTools".into(), "Edit,Write,Bash".into(),
        ]),
        "edit" => args.extend([
            "--permission-mode".into(), "acceptEdits".into(),
            "--permission-prompts".into(), "none".into(),
        ]),
        // Chạy được lệnh kiểm thử nhưng không có công cụ sửa tệp.
        "verify" => args.extend([
            "--permission-mode".into(), "auto".into(),
            "--disallowedTools".into(), "Edit,Write,NotebookEdit".into(),
        ]),
        "turbo" => args.extend([
            "--permission-mode".into(), "bypassPermissions".into(),
            "--dangerously-skip-permissions".into(),
        ]),
        _ => args.extend(["--permission-mode".into(), "auto".into()]),
    }
    if !spec.model.is_empty() {
        args.extend(["--model".into(), spec.model.clone()]);
    }
    if !spec.effort.is_empty() {
        args.extend(["--effort".into(), spec.effort.clone()]);
    }
    if !spec.strict_read_only {
        for dir in context_dirs(config, spec).into_iter().chain(skill_dirs(config, spec)) {
            args.extend(["--add-dir".into(), dir]);
        }
    }
    // Lượt remote: chỉ nạp MCP từ `--mcp-config` (rỗng), bỏ mọi MCP cá nhân.
    if spec.is_restricted() && !spec.strict_read_only { args.extend(["--mcp-config", r#"{"mcpServers":{}}"#, "--strict-mcp-config"].map(String::from)); }
    if spec.ephemeral {
        args.push("--no-session-persistence".into());
    } else if let Some(sid) = &spec.native_session_id {
        if !sid.trim().is_empty() {
            args.extend(["-r".into(), sid.clone()]);
        }
    } else {
        let short_title: String = spec.thread_title.chars().take(48).collect();
        let prefix = spec.workspace_id.as_deref().filter(|s| !s.is_empty()).unwrap_or("Cascade");
        args.extend(["-n".into(), format!("[{prefix}] {short_title}")]);
    }
    args
}
