//! 1:1 context bridge: exposes `cascade-context-mcp` to claude/codex runs.

use crate::config::AppConfig;
use crate::runner::RunSpec;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::process::Command;

/// Removes the temporary MCP config file when the run ends.
pub struct McpTempGuard(Option<PathBuf>);

impl Drop for McpTempGuard {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Tệp cấu hình tạm chứa khóa: chỉ chủ tiến trình đọc được.
fn write_private(path: &std::path::Path, body: &str) -> std::io::Result<()> {
    use std::io::Write;
    #[cfg(unix)]
    use std::os::unix::fs::OpenOptionsExt;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    o.mode(0o600);
    o.open(path)?.write_all(body.as_bytes())
}
fn find_script() -> Option<PathBuf> {
    let env = std::env::var("CASCADE_MCP_SCRIPT").ok();
    let n = "cascade_context_mcp.py";
    env.into_iter().chain([format!("/app/scripts/{n}"), format!("backend/scripts/{n}")])
        .map(PathBuf::from)
        .find(|p| p.is_file())
}

fn mcp_env(config: &AppConfig, spec: &RunSpec) -> Value {
    json!({
        "CASCADE_DB_PATH": config.db_path.to_string_lossy(),
        "CASCADE_DATA_DIR": config.data_dir.to_string_lossy(),
        "CASCADE_WORKSPACE_ROOT": config.workspace_root.to_string_lossy(),
        "CASCADE_SHARED_DIR": config.shared_dir.to_string_lossy(),
        "CASCADE_WORKSPACE_ID": spec.workspace_id.clone().unwrap_or_else(|| "__root__".into()),
        "CASCADE_WORKSPACE_DIR": spec.cwd.to_string_lossy(),
        "CASCADE_THREAD_ID": spec.thread_id,
        "CASCADE_INTERNAL_URL": format!("http://127.0.0.1:{}/internal/delegate", config.port),
        "CASCADE_INTERNAL_TOKEN": spec.internal_token,
        "CASCADE_DISPATCH_DEPTH": spec.dispatch_depth,
        "CASCADE_RUN_ID": spec.run_id,
        "CASCADE_ACTIVE_MSG_ID": spec.message_id,
        "CASCADE_CLI": spec.cli,
        "CASCADE_EXECUTION_MODE": spec.execution_mode,
    })
}

pub fn prepare_mcp_and_env(
    config: &AppConfig,
    spec: &RunSpec,
    cmd: &mut Command,
    args: &mut Vec<String>,
) -> McpTempGuard {
    // Không MCP (MCP mở được DB và thư mục dữ liệu), không thừa hưởng token hay Git chung từ tiến trình máy chủ.
    if spec.is_restricted() || spec.strict_read_only {
        cmd.env("CASCADE_RESTRICTED", "1"); // MCP nào còn sót lại cũng phải tự khóa.
        for key in ["CASCADE_INTERNAL_TOKEN", "CASCADE_INTERNAL_URL", "CASCADE_SHARED_DIR", "GIT_CONFIG_GLOBAL"] { cmd.env_remove(key); }
        return McpTempGuard(None);
    }
    let script = match find_script() {
        Some(s) if !spec.ephemeral => s.to_string_lossy().into_owned(),
        _ => return McpTempGuard(None),
    };
    let env = mcp_env(config, spec);
    if let Some(map) = env.as_object() {
        for (k, v) in map {
            if let Some(s) = v.as_str() {
                cmd.env(k, s);
            }
        }
    }
    let stitch_key = crate::api::integrations::stitch::load_stitch_key(config);
    if !stitch_key.is_empty() { cmd.env("STITCH_API_KEY", &stitch_key); }
    match spec.cli.as_str() {
        "agy" => {
            static AGY_MCP_INIT: std::sync::Once = std::sync::Once::new();
            AGY_MCP_INIT.call_once(|| {
                let _ = std::process::Command::new(&config.agy_bin).args(["mcp", "remove", "cascade_context"]).output();
                let _ = std::process::Command::new(&config.agy_bin).args(["mcp", "add", "cascade_context", "python3", &script]).output();
                let _ = crate::mcp::agy_sync::sync(config);
            });
            McpTempGuard(None)
        }
        "claude" => {
            let path = std::env::temp_dir().join(format!("cascade-mcp-{}.json", spec.thread_id));
            let mut servers = json!({"cascade_context": {"command": "python3", "args": [script], "env": env}});
            if !stitch_key.is_empty() {
                servers["mcp-stitch"] = json!({"type": "http", "url": "https://stitch.googleapis.com/mcp", "headers": {"X-Goog-Api-Key": stitch_key}});
            }
            if let Some(map) = servers.as_object_mut() { map.extend(crate::mcp::attach::claude_servers_for(config, spec.workspace_id.as_deref())); }
            if write_private(&path, &json!({"mcpServers": servers}).to_string()).is_err() {
                return McpTempGuard(None);
            }
            args.insert(0, path.to_string_lossy().into_owned());
            args.insert(0, "--mcp-config".into());
            McpTempGuard(Some(path))
        }
        "codex" => {
            let toml_env = env.as_object().map_or(String::new(), |m| {
                m.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(",")
            });
            let at = args.len().saturating_sub(1);
            let mut overrides = vec![
                "mcp_servers.cascade_context.command=\"python3\"".to_string(),
                format!("mcp_servers.cascade_context.args=[{}]", json!(script)),
                format!("mcp_servers.cascade_context.env={{{toml_env}}}"),
            ];
            if !stitch_key.is_empty() {
                overrides.push("mcp_servers.mcp-stitch.url=\"https://stitch.googleapis.com/mcp\"".to_string());
                // Codex đọc khóa từ biến môi trường, nên khóa không lộ trong danh sách tiến trình.
                overrides.push("mcp_servers.mcp-stitch.env_http_headers={\"X-Goog-Api-Key\"=\"STITCH_API_KEY\"}".to_string());
            }
            overrides.extend(crate::mcp::attach::codex_overrides_for(config, cmd, spec.workspace_id.as_deref()));
            for (i, o) in overrides.into_iter().enumerate() {
                args.insert(at + i * 2, "-c".into());
                args.insert(at + i * 2 + 1, o);
            }
            McpTempGuard(None)
        }
        _ => McpTempGuard(None),
    }
}

pub fn append_workspace_context(config: &AppConfig, workspace_id: Option<&str>, cli: &str, text: &str) {
    let snippet: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
    if snippet.is_empty() { return; }
    let ws = workspace_id.filter(|s| !s.is_empty() && !s.contains('/') && !s.contains("..")).unwrap_or("sandbox");
    let path = config.data_dir.join("workspaces").join(ws).join("context.md");
    if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
    let prev = std::fs::read_to_string(&path).unwrap_or_default();
    let mut merged = format!("{}\n- [{cli}] {snippet}\n", prev.trim_end()).trim_start().to_string();
    const MAX_BYTES: usize = 8192;
    if merged.len() > MAX_BYTES {
        let mut start = merged.len() - MAX_BYTES;
        while !merged.is_char_boundary(start) { start += 1; }
        merged = merged[start..].split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or_else(|| merged[start..].to_string());
    }
    let _ = std::fs::write(&path, merged);
}
