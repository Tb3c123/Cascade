//! Skill thật sự được mở: bắt từ dòng gốc của ba CLI, tra bốn nguồn, lưu và trả theo trang tin nhắn.
#[allow(dead_code)]
mod common;
use axum::body::Body;
use axum::http::{header, Request};
use cascade_server::api::build_router;
use cascade_server::runner::RunSpec;
use cascade_server::skills::{live::Watcher, store};
use cascade_server::state::AppState;
use common::{new_test_app, send, setup_active_session, TestApp};
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, time::Duration};

const MD: &str = "---\nname: x\ndescription: d\n---\n";

fn put(dir: &Path) -> String {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("SKILL.md"), MD).unwrap();
    dir.join("SKILL.md").display().to_string()
}

/// Có đủ bốn nguồn; trả đường dẫn của skill `kit`, `workspace`.
fn seed(app: &TestApp) -> (String, String) {
    let cfg = &app.config;
    put(&cfg.data_dir.join("skills/mine"));
    let clis = json!(["agy", "claude", "codex"]);
    fs::write(cfg.data_dir.join("skills.json"), json!({ "skills": { "mine": { "clis": clis, "enabled": true, "updated_at": 1 } } }).to_string()).unwrap();
    let sha = "c".repeat(40);
    put(&cfg.data_dir.join("plugins/o-demo").join(&sha).join("skills/helper"));
    fs::write(cfg.data_dir.join("plugins.json"), json!({ "plugins": { "o-demo": { "url": "https://github.com/o/demo", "sha": sha,
        "enabled": true, "clis": clis, "updated_at": 1, "name": "demo", "description": "",
        "skills": [{ "slug": "helper", "name": "helper", "description": "d", "dir": "skills/helper", "digest": "" }],
        "mcp": [], "ignored": [], "partial": false, "symlinks_skipped": 0 } } }).to_string()).unwrap();
    store::resync(cfg).unwrap();
    (put(&cfg.shared_dir.join("dev_skills/rust-pro")), put(&cfg.workspace_root.join("Cascade/.claude/skills/ship")))
}

fn watcher(app: &TestApp, cli: &str) -> Watcher {
    Watcher::new(&app.config, &RunSpec {
        thread_id: "t".into(), workspace_id: None, cli: cli.into(), model: String::new(), effort: String::new(),
        execution_mode: "auto".into(), cwd: app.config.workspace_root.join("Cascade"), attach_shared_dir: true, native_session_id: None,
        thread_title: "x".into(), prompt: "x".into(), ephemeral: false, bwrap_ready: true, dispatch_depth: 0,
        internal_token: "tok".into(), run_id: "r".into(), message_id: "m".into(), strict_read_only: false,
    })
}

fn claude(name: &str, input: Value) -> String {
    json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "1", "name": name, "input": input }] } }).to_string()
}

#[test]
fn every_cli_is_watched_and_every_source_is_resolved() {
    let app = new_test_app();
    let (kit, own) = seed(&app);
    let active = |cli: &str, slug: &str| app.config.data_dir.join("active-skills").join(cli).join(slug).join("SKILL.md").display().to_string();
    let seen = |w: &mut Watcher, line: String| -> Vec<(String, &'static str, Option<String>)> {
        w.record(&line).into_iter().map(|h| (h.slug, h.source, h.plugin_id)).collect()
    };
    let hit = |slug: &str, source: &'static str| vec![(slug.to_string(), source, None)];

    let mut w = watcher(&app, "claude");
    assert_eq!(seen(&mut w, claude("Read", json!({ "file_path": active("claude", "mine") }))), hit("mine", "custom"));
    assert_eq!(seen(&mut w, claude("Read", json!({ "file_path": active("claude", "helper") }))), [("helper".into(), "plugin", Some("o-demo".into()))]);
    // Đường dẫn nằm sau mốc 120 ký tự của phần tóm tắt công cụ.
    assert_eq!(seen(&mut w, claude("Read", json!({ "a": "x".repeat(300), "file_path": kit }))), hit("rust-pro", "kit"));
    assert!(seen(&mut w, claude("Read", json!({ "file_path": kit }))).is_empty(), "một lượt chỉ báo một lần");
    assert_eq!(seen(&mut w, claude("Skill", json!({ "skill": "ship" }))), hit("ship", "workspace"));
    let result = json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "content": own }] } }).to_string();
    let mut w = watcher(&app, "claude");
    for line in [result, claude("Read", json!({ "file_path": "/khong/co/SKILL.md" })), claude("Skill", json!({ "skill": "../rust-pro" })),
        claude("Write", json!({ "file_path": kit }))] {
        assert!(seen(&mut w, line.clone()).is_empty(), "{line}");
    }

    let codex = |cmd: String| json!({ "type": "item.started", "item": { "id": "1", "type": "command_execution", "command": cmd } }).to_string();
    let mut w = watcher(&app, "codex");
    assert!(seen(&mut w, codex(format!("bash -lc 'grep -n x {kit}; ls {own}; cat {}'", kit.replace("rust-pro", "*")))).is_empty());
    assert_eq!(seen(&mut w, codex(format!("bash -lc \"sed -n '1,200p' {kit}\""))), hit("rust-pro", "kit"));
    assert_eq!(seen(&mut w, codex("cat .claude/skills/ship/SKILL.md".into())), hit("ship", "workspace"));

    let agy = |params: Value| json!({ "type": "step_update", "step_update": { "tool_name": "read_file", "state": "started",
        "tool_info": { "parameters": params } } }).to_string();
    let mut w = watcher(&app, "agy");
    assert_eq!(seen(&mut w, agy(json!({ "path": active("agy", "mine") }))), hit("mine", "custom"));
    assert_eq!(seen(&mut w, agy(json!(json!({ "path": own }).to_string()))), hit("ship", "workspace"));
}

#[tokio::test]
async fn used_and_assigned_skills_are_streamed_and_paged_with_messages() {
    let app = new_test_app();
    let (kit, own) = seed(&app);
    let bin = app.root.join("claude-skill");
    fs::write(app.root.join("dong"), format!("{}\n{}\n", claude("Read", json!({ "file_path": own })), claude("Read", json!({ "file_path": kit })))).unwrap();
    fs::write(&bin, format!("#!/bin/sh\n[ \"$1\" = \"--mcp-config\" ] || [ \"$1\" = \"-p\" ] || exit 0\ncat '{0}/dong' '{0}/dong'\n", app.root.display())).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    let st = AppState::new(cfg, app.db.clone());
    let router = build_router(st.clone());
    let (cookie, csrf, _) = setup_active_session(&router).await;
    let call = |method: &str, uri: String, body: Value| Request::builder().method(method).uri(uri).header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/json").header("x-csrf-token", &csrf).body(Body::from(body.to_string())).unwrap();
    let new = json!({ "title": "S", "workspace_id": "cascade", "skills": ["rust-pro"] });
    let (_, _, thr) = send(&router, call("POST", "/api/threads".into(), new)).await;
    let base = format!("/api/threads/{}/messages", thr["id"].as_str().unwrap());
    let (_, _, turn) = send(&router, call("POST", base.clone(), json!({ "content": "x", "cli": "claude", "auto_failover": false }))).await;
    let ch = st.runs.get(turn["run_id"].as_str().unwrap_or_else(|| panic!("{turn} {thr}"))).unwrap();
    while !ch.is_finished() { tokio::time::sleep(Duration::from_millis(20)).await; }

    let mid = turn["message_id"].as_str().unwrap();
    let (_, _, page) = send(&router, call("GET", base.clone(), Value::Null)).await;
    let rows: Vec<_> = page["skills"][mid].as_array().unwrap().iter()
        .map(|s| (s["slug"].as_str().unwrap(), s["kind"].as_str().unwrap(), s["source"].as_str().unwrap(), s["worker_id"].is_null())).collect();
    assert_eq!(rows, [("rust-pro", "assigned", "kit", true), ("ship", "read", "workspace", true), ("rust-pro", "read", "kit", true)]);
    let (replay, ..) = st.runs.subscribe(thr["id"].as_str().unwrap(), turn["run_id"].as_str().unwrap(), None).unwrap();
    let events: Vec<_> = replay.iter().filter(|e| e.event == "skill_used").collect();
    assert!(events.len() == 3 && events[1].data["message_id"] == mid && events[1].data["at"].is_i64(), "{events:?}");
    let (_, _, older) = send(&router, call("GET", format!("{base}?before_seq=2"), Value::Null)).await;
    assert_eq!((older["items"].as_array().unwrap().len(), &older["skills"]), (1, &json!({})), "chỉ skill của trang đang xem");
}
