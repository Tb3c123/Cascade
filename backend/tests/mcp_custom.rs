//! MCP tùy chỉnh: kiểm dữ liệu, khóa mã hóa, gắn cho 3 CLI, xem không lộ khóa/env, xóa; quét MCP cài ngoài.

#[allow(dead_code)]
mod common;

use cascade_server::error::AppError;
use cascade_server::mcp::{self, agy_sync, attach, custom, external, Update};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;

const TOKEN: &str = "koa_TESTSECRET9876";

fn input(v: Value) -> custom::CustomIn { serde_json::from_value(v).unwrap() }

#[test]
fn custom_mcp_flow() {
    let app = common::new_test_app();
    let mut cfg = app.config.clone();
    let log = app.root.join("agy.log");
    let agy = app.root.join("agy");
    fs::write(&agy, format!("#!/bin/sh\necho \"$*\" >> {}\n", log.display())).unwrap();
    fs::set_permissions(&agy, fs::Permissions::from_mode(0o755)).unwrap();
    cfg.agy_bin = agy.to_string_lossy().into_owned();
    let c = &cfg;

    let bad = |v: Value| matches!(custom::upsert(c, input(v)), Err(AppError::BadRequest(_)));
    assert!(bad(json!({"id": "github", "kind": "http", "url": "https://x.dev"})), "trùng preset");
    assert!(bad(json!({"id": "Koa!", "kind": "http", "url": "https://x.dev"})), "slug sai");
    assert!(bad(json!({"id": "koa", "kind": "http", "url": "ftp://x"})), "URL sai");
    assert!(bad(json!({"id": "koa", "kind": "stdio", "command": ""})), "thiếu lệnh");
    assert!(bad(json!({"id": "koa", "kind": "sse", "url": "https://x.dev"})), "kiểu sai");

    custom::upsert(c, input(json!({"id": "koa", "name": "KOA", "kind": "http", "url": "https://koa.example/mcp",
        "enabled": true, "clis": ["claude", "codex", "agy"], "secret": TOKEN, "create": true}))).unwrap();
    assert!(bad(json!({"id": "koa", "kind": "http", "url": "https://koa.example/mcp", "create": true})), "đã có");
    custom::upsert(c, input(json!({"id": "tool-x", "kind": "stdio", "command": "node", "args": ["srv.js"],
        "env": {"API_TOKEN": "envsecret123"}, "secret_env": "TOOL_KEY", "secret": TOKEN, "enabled": true, "clis": ["claude"]}))).unwrap();
    assert!(!fs::read_to_string(c.data_dir.join("mcp.json")).unwrap().contains("TESTSECRET"), "khóa đã mã hóa");

    let view = mcp::routes::view(c).to_string();
    assert!(!view.contains("TESTSECRET") && !view.contains("envsecret123"), "view không lộ khóa/env");
    let v = mcp::routes::view(c);
    let koa = v["custom"].as_array().unwrap().iter().find(|x| x["id"] == "koa").unwrap().clone();
    assert_eq!((koa["has_secret"].clone(), koa["hint"].clone()), (true.into(), "…9876".into()));

    let claude = attach::claude_servers(c);
    assert_eq!(claude["koa"]["headers"]["Authorization"], format!("Bearer {TOKEN}"));
    assert_eq!(claude["tool-x"]["env"]["TOOL_KEY"], TOKEN);
    assert_eq!(claude["tool-x"]["env"]["API_TOKEN"], "envsecret123");
    let mut cmd = tokio::process::Command::new("true");
    let codex = attach::codex_overrides(c, &mut cmd);
    assert!(codex.iter().any(|o| o == "mcp_servers.koa.bearer_token_env_var=\"CASCADE_MCP_KOA\""), "{codex:?}");
    assert!(!codex.join(" ").contains("TESTSECRET") && !codex.iter().any(|o| o.contains("tool-x")));

    // Sửa: giữ khóa và env `KEEP`, đổi CLI qua API chung.
    custom::upsert(c, input(json!({"id": "tool-x", "kind": "stdio", "command": "node", "args": ["srv.js", "--v"],
        "env": {"API_TOKEN": custom::KEEP}, "secret_env": "TOOL_KEY"}))).unwrap();
    assert_eq!(attach::claude_servers(c)["tool-x"]["env"]["API_TOKEN"], "envsecret123");
    mcp::update(c, "tool-x", Update { clis: Some(vec!["codex".into()]), ..Default::default() }).unwrap();
    assert!(mcp::active(c, "codex").iter().any(|a| a.id == "tool-x" && a.secret.as_deref() == Some(TOKEN)));

    assert!(agy_sync::sync(c).is_empty());
    let calls = fs::read_to_string(&log).unwrap();
    assert!(calls.contains(&format!("mcp add -H Authorization: Bearer {TOKEN} koa https://koa.example/mcp")), "{calls}");
    custom::delete(c, "koa").unwrap();
    assert!(matches!(custom::delete(c, "koa"), Err(AppError::NotFound(_))));
    assert!(mcp::active(c, "claude").iter().all(|a| a.id != "koa"));
}

#[test]
fn external_scan_parsers() {
    let mut out = BTreeMap::new();
    let claude = json!({"mcpServers": {"ctx": {"type": "http", "url": "https://u:p@ctx.dev/mcp?token=abc",
        "headers": {"Authorization": "Bearer zzz"}}, "cascade_context": {"command": "python3"}},
        "projects": {"/p": {"mcpServers": {"fs": {"command": "npx", "args": ["-y", "--key=secret"], "env": {"K": "secret"}}}}}});
    external::parse_claude(&claude, &mut out);
    external::parse_codex("[mcp_servers.fs]\ncommand = \"npx\"\n[mcp_servers.fs.env]\nK = \"secret\"\n[mcp_servers.\"web\"]\nurl = \"https://web.dev/mcp\"\nbearer_token_env_var = \"X\"\n", &mut out);
    let agy = "NAME             TYPE   STATUS   COMMAND/URL\ncascade_context  stdio  enabled  python3 /a.py\nkoa  http  enabled  https://koa.dev/mcp\nown  stdio  enabled  uvx tool --token secret\n";
    external::parse_agy(agy, &["koa".to_string()], &mut out);
    let all = serde_json::to_string(&out.values().collect::<Vec<_>>()).unwrap();
    assert!(!all.contains("secret") && !all.contains("abc") && !all.contains("zzz") && !all.contains("u:p"), "{all}");
    assert_eq!(out.keys().collect::<Vec<_>>(), ["ctx", "fs", "own", "web"]);
    assert_eq!(out["ctx"].source, "https://ctx.dev/mcp");
    assert_eq!((out["fs"].clis.clone(), out["fs"].source.clone()), (vec!["claude".to_string(), "codex".into()], "npx".into()));
    assert_eq!((out["web"].kind.as_str(), out["own"].clis[0].as_str()), ("http", "agy"));
}
