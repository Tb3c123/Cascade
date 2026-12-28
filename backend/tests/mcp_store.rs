//! `mcp.json`: tệp hỏng không bị ghi đè, lưu đồng thời và đồng bộ agy xen giữa không mất dữ liệu; codex trùng biến khóa.

#[allow(dead_code)]
mod common;

use cascade_server::error::AppError;
use cascade_server::mcp::{self, agy_sync, attach, custom, Update};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

fn input(v: Value) -> custom::CustomIn { serde_json::from_value(v).unwrap() }

fn http(id: &str) -> custom::CustomIn {
    input(json!({ "id": id, "kind": "http", "url": "https://x.example/mcp", "create": true }))
}

#[test]
fn broken_file_is_kept() {
    let app = common::new_test_app();
    let c = &app.config;
    let file = c.data_dir.join("mcp.json");
    fs::write(&file, "{\"servers\": hỏng").unwrap();
    assert!(matches!(mcp::load_strict(c), Err(AppError::Conflict(_))));
    assert!(custom::upsert(c, http("koa")).is_err());
    assert!(custom::delete(c, "koa").is_err());
    assert!(mcp::update(c, "context7", Update { enabled: Some(true), ..Default::default() }).is_err());
    assert_eq!(agy_sync::sync(c).len(), 1);
    assert_eq!(fs::read_to_string(&file).unwrap(), "{\"servers\": hỏng");
}

#[test]
fn concurrent_writes_and_agy_sync_keep_everything() {
    let app = common::new_test_app();
    let mut cfg = app.config.clone();
    let agy = app.root.join("agy");
    let marker = app.root.join("agy.started");
    fs::write(&agy, format!("#!/bin/sh\ntouch {}\nsleep 1\n", marker.display())).unwrap();
    fs::set_permissions(&agy, fs::Permissions::from_mode(0o755)).unwrap();
    cfg.agy_bin = agy.to_string_lossy().into_owned();
    let c = &cfg;
    custom::upsert(c, input(json!({ "id": "first", "kind": "http", "url": "https://x.example/mcp", "enabled": true, "clis": ["agy"] }))).unwrap();

    std::thread::scope(|s| {
        let sync = s.spawn(|| agy_sync::sync(c));
        while !marker.exists() { std::thread::sleep(Duration::from_millis(20)); }
        for i in 0..6 {
            s.spawn(move || custom::upsert(c, http(&format!("srv{i}"))).unwrap());
        }
        assert!(sync.join().unwrap().is_empty());
    });
    let s = mcp::load_strict(c).unwrap();
    assert_eq!((s.custom.len(), s.agy_synced.clone()), (7, vec!["first".to_string()]));
    let mode = fs::metadata(c.data_dir.join("mcp.json")).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn codex_skips_duplicate_secret_env() {
    let app = common::new_test_app();
    let c = &app.config;
    for (id, secret) in [("one", "first-secret-111"), ("two", "second-secret-222")] {
        custom::upsert(c, input(json!({ "id": id, "kind": "stdio", "command": "node", "secret_env": "API_KEY",
            "secret": secret, "enabled": true, "clis": ["codex", "claude"] }))).unwrap();
    }
    let mut cmd = tokio::process::Command::new("true");
    let out = attach::codex_overrides(c, &mut cmd).join("\n");
    assert!(out.contains("mcp_servers.one.command") && !out.contains("mcp_servers.two"), "{out}");
    let key = cmd.as_std().get_envs().find(|(k, _)| *k == "API_KEY").and_then(|(_, v)| v);
    assert_eq!(key, Some(std::ffi::OsStr::new("first-secret-111")));
    let warnings = attach::codex_usable(c).1;
    assert!(warnings.len() == 1 && warnings[0].contains("API_KEY") && !warnings[0].contains("secret-"), "{warnings:?}");
    assert_eq!(attach::claude_servers(c).len(), 2, "claude tách env theo server nên giữ cả hai");
}
