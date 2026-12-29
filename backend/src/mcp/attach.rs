//! Gắn MCP đã bật vào một lượt chạy. claude: thêm vào tệp `--mcp-config` tạm (quyền 600, xóa khi xong);
//! codex: `-c mcp_servers...`, khóa và env đi qua biến môi trường nên không nằm trong dòng lệnh. agy: xem agy_sync.

use super::{active_for_workspace, attach_headers, Active, Key};
use crate::config::AppConfig;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use tokio::process::Command;

const CODEX_TIMEOUT_SEC: u32 = 60;
/// Biến MCP không được đặt đè lên tiến trình codex (không phân biệt hoa thường); `CASCADE_*` cũng bị chặn.
const PROTECTED: [&str; 22] = ["PATH", "HOME", "USER", "SHELL", "LD_PRELOAD", "LD_LIBRARY_PATH", "CODEX_HOME",
    "OPENAI_API_KEY", "ANTHROPIC_API_KEY", "GEMINI_API_KEY", "STITCH_API_KEY", "BASH_ENV", "ENV", "NODE_OPTIONS",
    "PYTHONSTARTUP", "PYTHONPATH", "OPENAI_BASE_URL", "HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "NO_PROXY", "SSL_CERT_FILE"];

fn protected(name: &str) -> bool {
    let up = name.to_ascii_uppercase();
    up.starts_with("CASCADE_") || PROTECTED.contains(&up.as_str())
}

fn is_bearer(name: &str, prefix: &str) -> bool { name == "Authorization" && prefix == "Bearer " }

/// `(biến đặt cho tiến trình codex, tên biến bị chặn)`. Khóa đè env trùng tên.
fn codex_vars(a: &Active) -> (BTreeMap<String, String>, Vec<String>) {
    let (mut vars, mut blocked) = (BTreeMap::new(), Vec::new());
    for (k, v) in a.env.iter().filter(|_| !a.is_http()) {
        if protected(k) { blocked.push(k.clone()); } else { vars.insert(k.clone(), v.clone()); }
    }
    if let (Some(name), Some(secret)) = (secret_env(a), a.secret.as_ref()) {
        match a.key.as_ref() {
            Some(Key::Env(_)) if protected(&name) => blocked.push(name),
            Some(Key::Header { name: h, prefix }) if !is_bearer(h, prefix) => { vars.insert(name, format!("{prefix}{secret}")); }
            _ => { vars.insert(name, secret.clone()); }
        }
    }
    vars.extend(attach_headers::vars(a));
    (vars, blocked)
}

/// Tên biến môi trường mang khóa: biến của server stdio, hoặc `CASCADE_MCP_<ID>` cho header.
pub fn secret_env(a: &Active) -> Option<String> {
    match a.key.as_ref()? {
        Key::Env(name) => Some(name.clone()),
        Key::Header { .. } => Some(format!("CASCADE_MCP_{}", a.id.to_uppercase().replace('-', "_"))),
    }
}

/// Giá trị header đầy đủ (kèm tiền tố như `Bearer `).
pub fn header(a: &Active) -> Option<(String, String)> {
    match (a.key.as_ref()?, a.secret.as_ref()?) {
        (Key::Header { name, prefix }, key) => Some((name.clone(), format!("{prefix}{key}"))),
        _ => None,
    }
}

pub fn claude_servers(cfg: &AppConfig) -> Map<String, Value> { claude_servers_for(cfg, None) }

pub fn claude_servers_for(cfg: &AppConfig, ws: Option<&str>) -> Map<String, Value> {
    let mut out = Map::new();
    for a in active_for_workspace(cfg, "claude", ws) {
        let v = if a.is_http() {
            let mut headers = Map::new();
            if let Some((h, val)) = header(&a) { headers.insert(h, val.into()); }
            headers.extend(a.headers.iter().map(|h| (h.name.clone(), h.value.clone().into())));
            json!({ "type": "http", "url": a.url, "headers": headers })
        } else {
            let mut env: Map<String, Value> = a.static_env.iter().chain(&a.env).map(|(k, v)| (k.clone(), v.clone().into())).collect();
            if let (Some(name), Some(key)) = (secret_env(&a), a.secret.as_ref()) { env.insert(name, key.clone().into()); }
            json!({ "command": a.command, "args": a.args, "env": env })
        };
        out.insert(a.id.clone(), v);
    }
    out
}

fn toml_str(s: &str) -> String { json!(s).to_string() }

/// codex nhận env và khóa qua biến môi trường của cả tiến trình: server sau dùng cùng tên biến với
/// giá trị khác thì bị bỏ. Trả `(server dùng được, cảnh báo)`; cảnh báo không chứa giá trị.
pub fn codex_usable(cfg: &AppConfig) -> (Vec<Active>, Vec<String>) { codex_usable_for(cfg, None) }

/// Lọc theo dự án trước khi xét trùng biến: tắt riêng một MCP cũng gỡ xung đột nó gây ra.
pub fn codex_usable_for(cfg: &AppConfig, ws: Option<&str>) -> (Vec<Active>, Vec<String>) {
    let mut taken: HashMap<String, String> = HashMap::new();
    let (mut usable, mut warnings) = (Vec::new(), Vec::new());
    for a in active_for_workspace(cfg, "codex", ws) {
        let (vars, blocked) = codex_vars(&a);
        if let Some((name, _)) = vars.iter().find(|(k, v)| taken.get(*k).is_some_and(|x| x != *v)) {
            warnings.push(format!("codex bỏ qua MCP {}: biến {name} trùng với MCP khác nhưng khác giá trị. Đổi tên biến để dùng cả hai.", a.name));
            continue;
        }
        if !blocked.is_empty() {
            warnings.push(format!("codex không truyền biến hệ thống {} cho MCP {}.", blocked.join(", "), a.name));
        }
        taken.extend(vars);
        usable.push(a);
    }
    (usable, warnings)
}

pub fn codex_overrides(cfg: &AppConfig, cmd: &mut Command) -> Vec<String> { codex_overrides_for(cfg, cmd, None) }

pub fn codex_overrides_for(cfg: &AppConfig, cmd: &mut Command, ws: Option<&str>) -> Vec<String> {
    let (usable, warnings) = codex_usable_for(cfg, ws);
    warnings.iter().for_each(|w| tracing::warn!("{w}"));
    usable.iter().flat_map(|a| codex_server(a, cmd)).collect()
}

/// Đối số `-c` của một server; khóa và env người dùng được đặt lên `cmd`.
pub fn codex_server(a: &Active, cmd: &mut Command) -> Vec<String> {
    let key = format!("mcp_servers.{}", a.id);
    let (vars, _) = codex_vars(a);
    cmd.envs(&vars);
    let mut out = vec![format!("{key}.startup_timeout_sec={CODEX_TIMEOUT_SEC}")];
    if a.is_http() {
        out.push(format!("{key}.url={}", toml_str(&a.url)));
        out.extend(attach_headers::overrides(a, &key));
        if let (Some(name), Some(Key::Header { name: h, prefix })) = (secret_env(a).filter(|n| vars.contains_key(n)), a.key.as_ref()) {
            if is_bearer(h, prefix) {
                out.push(format!("{key}.bearer_token_env_var={}", toml_str(&name)));
            } else {
                out.push(format!("{key}.env_http_headers={{{}={}}}", toml_str(h), toml_str(&name)));
            }
        }
        return out;
    }
    out.push(format!("{key}.command={}", toml_str(&a.command)));
    out.push(format!("{key}.args={}", json!(a.args)));
    // Env người dùng thắng env tĩnh trùng tên.
    let fixed: BTreeMap<&String, &String> = a.static_env.iter().filter(|(k, _)| !vars.contains_key(k)).map(|(k, v)| (k, v)).collect();
    if !fixed.is_empty() {
        let table: Vec<String> = fixed.iter().map(|(k, v)| format!("{}={}", toml_str(k), toml_str(v))).collect();
        out.push(format!("{key}.env={{{}}}", table.join(",")));
    }
    if !vars.is_empty() {
        out.push(format!("{key}.env_vars={}", json!(vars.keys().collect::<Vec<_>>())));
    }
    out
}
