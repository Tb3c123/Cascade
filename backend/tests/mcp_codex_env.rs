//! Codex: env đi qua môi trường tiến trình + `env_vars`, chặn biến hệ thống, xử lý trùng tên, thời gian chờ.

#[allow(dead_code)]
mod common;

use cascade_server::config::AppConfig;
use cascade_server::mcp::{attach, custom};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn add(c: &AppConfig, mut v: Value) {
    v["enabled"] = true.into();
    v["clis"] = json!(["codex"]);
    custom::upsert(c, serde_json::from_value(v).unwrap()).unwrap();
}

fn stdio(id: &str, env: Value) -> Value { json!({"id": id, "kind": "stdio", "command": "node", "env": env}) }

fn run(c: &AppConfig) -> (Vec<String>, BTreeMap<String, String>) {
    let mut cmd = tokio::process::Command::new("true");
    let out = attach::codex_overrides(c, &mut cmd);
    let envs = cmd.as_std().get_envs()
        .filter_map(|(k, v)| Some((k.to_str()?.to_string(), v?.to_str()?.to_string()))).collect();
    (out, envs)
}

#[test]
fn env_goes_through_process_env_and_protected_names_are_skipped() {
    let app = common::new_test_app();
    let c = &app.config;
    add(c, stdio("tool", json!({"API_TOKEN": "hidden-value-1", "path": "/evil", "HOME": "/evil2",
        "OpenAI_Api_Key": "evil3", "CASCADE_INTERNAL_TOKEN": "evil4"})));
    let mut keyed = stdio("keyed", json!({}));
    keyed["secret_env"] = "OPENAI_API_KEY".into();
    keyed["secret"] = "evil-secret-5".into();
    add(c, keyed);
    let (out, envs) = run(c);
    assert_eq!(envs, BTreeMap::from([("API_TOKEN".to_string(), "hidden-value-1".to_string())]));
    assert!(out.contains(&"mcp_servers.tool.env_vars=[\"API_TOKEN\"]".to_string()), "{out:?}");
    let line = out.join(" ");
    assert!(!line.contains("hidden-value-1") && !line.contains("evil") && !line.contains(".env="), "{line}");
    assert!(!out.iter().any(|o| o.starts_with("mcp_servers.keyed.env_vars")));
    assert_eq!(attach::codex_usable(c).1.len(), 2);
}

#[test]
fn same_name_needs_same_value() {
    let app = common::new_test_app();
    let c = &app.config;
    add(c, stdio("one", json!({"SHARED": "value-one"})));
    add(c, stdio("same", json!({"SHARED": "value-one"})));
    add(c, stdio("other", json!({"SHARED": "value-two"})));
    let (out, envs) = run(c);
    assert_eq!(envs["SHARED"], "value-one");
    assert!(out.iter().any(|o| o.starts_with("mcp_servers.same.")));
    assert!(!out.iter().any(|o| o.starts_with("mcp_servers.other.")), "{out:?}");
    let warnings = attach::codex_usable(c).1.join(" ");
    assert!(warnings.contains("SHARED") && !warnings.contains("value-"), "{warnings}");
}

#[test]
fn both_kinds_get_startup_timeout() {
    let app = common::new_test_app();
    let c = &app.config;
    add(c, stdio("local", json!({})));
    add(c, json!({"id": "web", "kind": "http", "url": "https://web.example/mcp"}));
    let (out, _) = run(c);
    for id in ["local", "web"] {
        assert!(out.contains(&format!("mcp_servers.{id}.startup_timeout_sec=60")), "{out:?}");
    }
}
