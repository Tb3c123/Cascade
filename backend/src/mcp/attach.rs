//! Gắn MCP đã bật vào một lượt chạy. claude: thêm vào tệp `--mcp-config` tạm (quyền 600, xóa khi xong);
//! codex: `-c mcp_servers...`, khóa đi qua biến môi trường nên không nằm trong dòng lệnh. agy: xem agy_sync.

use super::{active, Active, Key};
use crate::config::AppConfig;
use serde_json::{json, Map, Value};
use tokio::process::Command;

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

pub fn claude_servers(cfg: &AppConfig) -> Map<String, Value> {
    let mut out = Map::new();
    for a in active(cfg, "claude") {
        let v = if a.is_http() {
            let mut headers = Map::new();
            if let Some((h, val)) = header(&a) { headers.insert(h, val.into()); }
            json!({ "type": "http", "url": a.url, "headers": headers })
        } else {
            let mut env: Map<String, Value> = a.env.iter().map(|(k, v)| (k.clone(), v.clone().into())).collect();
            if let (Some(name), Some(key)) = (secret_env(&a), a.secret.as_ref()) { env.insert(name, key.clone().into()); }
            json!({ "command": a.command, "args": a.args, "env": env })
        };
        out.insert(a.id.clone(), v);
    }
    out
}

fn toml_str(s: &str) -> String { json!(s).to_string() }

pub fn codex_overrides(cfg: &AppConfig, cmd: &mut Command) -> Vec<String> {
    let mut out = Vec::new();
    for a in active(cfg, "codex") {
        let key = format!("mcp_servers.{}", a.id);
        if a.is_http() {
            out.push(format!("{key}.url={}", toml_str(&a.url)));
            if let (Some(name), Some(secret), Some(Key::Header { name: h, prefix })) = (secret_env(&a), a.secret.as_ref(), a.key.as_ref()) {
                if h == "Authorization" && prefix == "Bearer " {
                    cmd.env(&name, secret);
                    out.push(format!("{key}.bearer_token_env_var={}", toml_str(&name)));
                } else {
                    cmd.env(&name, format!("{prefix}{secret}"));
                    out.push(format!("{key}.env_http_headers={{{}={}}}", toml_str(h), toml_str(&name)));
                }
            }
            continue;
        }
        out.push(format!("{key}.command={}", toml_str(&a.command)));
        out.push(format!("{key}.args={}", json!(a.args)));
        out.push(format!("{key}.startup_timeout_sec=60"));
        if !a.env.is_empty() {
            let pairs: Vec<String> = a.env.iter().map(|(k, v)| format!("{k}={}", toml_str(v))).collect();
            out.push(format!("{key}.env={{{}}}", pairs.join(",")));
        }
        if let (Some(name), Some(secret)) = (secret_env(&a), a.secret.as_ref()) {
            cmd.env(&name, secret);
            out.push(format!("{key}.env_vars={}", json!([name])));
        }
    }
    out
}
