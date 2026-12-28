//! Env của MCP tùy chỉnh: mã hóa trên đĩa, chuyển env rõ cũ, sai khóa chủ, `KEEP` khi đổi tên biến.

#[allow(dead_code)]
mod common;

use cascade_server::config::AppConfig;
use cascade_server::error::AppError;
use cascade_server::mcp::{self, attach, custom, env_enc, probe};
use serde_json::{json, Value};
use std::fs;

fn save(c: &AppConfig, env: Value) -> Result<(), AppError> {
    let v = json!({"id": "tool", "kind": "stdio", "command": "node", "env": env, "enabled": true, "clis": ["claude", "codex", "agy"]});
    custom::upsert(c, serde_json::from_value(v).unwrap())
}

fn raw(c: &AppConfig) -> String { fs::read_to_string(c.data_dir.join("mcp.json")).unwrap() }

fn stored(c: &AppConfig, k: &str) -> String { mcp::load(c).custom[0].def.env[k].clone() }

#[test]
fn env_is_sealed_and_empty_stays_empty() {
    let app = common::new_test_app();
    let c = &app.config;
    save(c, json!({"EMPTY": "", "TOKEN": "plain-value-123", "LOOKS": "enc:v1:abcd"})).unwrap();
    assert!(!raw(c).contains("plain-value-123") && !raw(c).contains("enc:v1:abcd"));
    assert_eq!(stored(c, "EMPTY"), "");
    assert!(stored(c, "TOKEN").starts_with(env_enc::PREFIX));
    let env = &attach::claude_servers(c)["tool"]["env"];
    assert_eq!((env["EMPTY"].as_str(), env["TOKEN"].as_str(), env["LOOKS"].as_str()),
        (Some(""), Some("plain-value-123"), Some("enc:v1:abcd")));
    let view = mcp::routes::view(c);
    let item = &view["custom"][0];
    assert_eq!((item["has_env"].clone(), item["env_encrypted"].clone(), item["env_error"].clone()), (true.into(), true.into(), false.into()));
    assert!(!view.to_string().contains("plain-value-123") && !view.to_string().contains(env_enc::PREFIX));
}

#[test]
fn migrate_seals_old_plaintext_once() {
    let app = common::new_test_app();
    let c = &app.config;
    env_enc::migrate_plaintext_envs(c).unwrap();
    assert!(!c.data_dir.join("mcp.json").exists(), "không có gì thì không ghi");
    let old = json!({"custom": [{"id": "tool", "name": "Tool", "kind": "stdio", "command": "node",
        "env": {"A": "legacy-secret-1", "B": ""}, "enabled": true, "clis": ["claude"]}]});
    fs::write(c.data_dir.join("mcp.json"), old.to_string()).unwrap();
    env_enc::migrate_plaintext_envs(c).unwrap();
    let after = raw(c);
    assert!(!after.contains("legacy-secret-1") && after.contains(env_enc::PREFIX));
    assert_eq!(stored(c, "B"), "");
    env_enc::migrate_plaintext_envs(c).unwrap();
    assert_eq!(raw(c), after, "lần hai không ghi lại");
    assert_eq!(attach::claude_servers(c)["tool"]["env"]["A"], "legacy-secret-1");
}

#[tokio::test]
async fn wrong_master_key_attaches_nothing() {
    let app = common::new_test_app();
    save(&app.config, json!({"TOKEN": "plain-value-123"})).unwrap();
    let mut c = app.config.clone();
    c.master_key = [9u8; 32];
    assert!(attach::claude_servers(&c).is_empty());
    assert!(mcp::active(&c, "agy").is_empty());
    let mut cmd = tokio::process::Command::new("true");
    assert!(attach::codex_overrides(&c, &mut cmd).is_empty());
    assert_eq!(cmd.as_std().get_envs().count(), 0);
    assert_eq!(mcp::routes::view(&c)["custom"][0]["env_error"], true);
    assert_eq!(env_enc::warnings(&c, &mcp::load(&c)).len(), 1);
    let r = probe::test(&c, "tool").await.unwrap();
    assert!(!r.ok && !r.error.unwrap().contains(env_enc::PREFIX));
}

#[test]
fn keep_needs_an_existing_key() {
    let app = common::new_test_app();
    let c = &app.config;
    assert!(matches!(save(c, json!({"A": custom::KEEP})), Err(AppError::BadRequest(_))), "tạo mới");
    save(c, json!({"A": "value-aaaa"})).unwrap();
    let before = raw(c);
    assert!(matches!(save(c, json!({"RENAMED": custom::KEEP})), Err(AppError::BadRequest(_))));
    assert_eq!(raw(c), before);
    save(c, json!({"A": custom::KEEP})).unwrap();
    assert_eq!(attach::claude_servers(c)["tool"]["env"]["A"], "value-aaaa");
}
