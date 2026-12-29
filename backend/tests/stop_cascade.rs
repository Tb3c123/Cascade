mod common;
use axum::body::Body;
use axum::http::{header, Request};
use cascade_server::api::build_router;
use cascade_server::runner::{process::run_cli_process, stream::RunHub, RunSpec};
use cascade_server::state::AppState;
use common::{new_test_app, send, TestApp};
use serde_json::json;
use std::{fs, os::unix::fs::PermissionsExt, time::Duration};
use tokio::sync::{mpsc, watch};

/// CLI giả: đánh dấu đã chạy rồi ngủ lâu.
fn slow_cli(app: &TestApp) -> (cascade_server::config::AppConfig, std::path::PathBuf) {
    let (bin, mark) = (app.root.join("claude-cham"), app.root.join("da-chay"));
    fs::write(&bin, format!("#!/bin/sh\ncase \"$*\" in */usage*) exit 1;; esac\ntouch '{}'\nsleep 30\n", mark.display())).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    (cfg, mark)
}

#[test]
fn stop_reaches_children_attached_before_and_after() {
    let hub = RunHub::default();
    let (parent, early) = (hub.create("cha", "t"), hub.create("con1", "t1"));
    let grand = hub.create("chau", "t3");
    early.attach_child(&grand);
    parent.attach_child(&early);
    assert!(!early.is_cancelled());
    hub.stop("t", "cha");
    assert!(parent.is_cancelled() && early.is_cancelled() && grand.is_cancelled());
    let late = hub.create("con2", "t2");
    parent.attach_child(&late);
    assert!(late.is_cancelled() && *late.cancel_rx().borrow());
}

#[tokio::test]
async fn already_cancelled_run_never_spawns() {
    let app = new_test_app();
    let (cfg, mark) = slow_cli(&app);
    let spec = RunSpec {
        thread_id: "t".into(), workspace_id: None, cli: "claude".into(), model: "sonnet".into(),
        effort: "low".into(), execution_mode: "auto".into(), cwd: app.root.clone(),
        attach_shared_dir: false, native_session_id: None, thread_title: "x".into(), prompt: "x".into(),
        ephemeral: true, bwrap_ready: false, dispatch_depth: 1,
        internal_token: String::new(), run_id: String::new(), message_id: String::new(), strict_read_only: false,
    };
    let (_tx, rx) = watch::channel(true);
    let (sig_tx, _sig_rx) = mpsc::unbounded_channel();
    let out = run_cli_process(&cfg, &spec, rx, sig_tx).await.unwrap();
    assert!(out.cancelled && !mark.exists());
}

#[tokio::test]
async fn stopping_parent_cancels_running_workers() {
    let app = new_test_app();
    let (cfg, mark) = slow_cli(&app);
    app.db.run(|c| {
        c.execute_batch("INSERT INTO threads (id, title, created_at, updated_at) VALUES ('goc', 'Lead', 1, 1);
            INSERT INTO threads (id, title, workspace_id, agent_role, created_at, updated_at) VALUES ('dich', 'QA', 'ws', 'dev-qa', 1, 1);
            INSERT INTO messages (id, thread_id, seq, run_id, role, content, status, created_at)
              VALUES ('m1', 'goc', 1, 'r', 'assistant', '', 'streaming', 1);").unwrap();
        Ok(())
    }).await.unwrap();
    let st = AppState::new(cfg, app.db.clone());
    let router = build_router(st.clone());
    // Worker ephemeral, rồi worker chạy trong Thread của vai trò.
    for (run, ws) in [("r1", ""), ("r2", "ws")] {
        let _ = fs::remove_file(&mark);
        st.runs.create(run, "goc");
        let body = json!({ "cli": "claude", "role": "dev-qa", "prompt": "x", "model": "sonnet",
            "thread_id": "goc", "run_id": run, "message_id": "m1", "workspace_id": ws });
        let req = Request::post("/internal/delegate").header(header::CONTENT_TYPE, "application/json")
            .header("x-internal-token", &st.internal_token).body(Body::from(body.to_string())).unwrap();
        let r = router.clone();
        let call = tokio::spawn(async move { send(&r, req).await.2 });
        while !mark.exists() { tokio::time::sleep(Duration::from_millis(20)).await; }
        st.runs.stop("goc", run);
        let out = tokio::time::timeout(Duration::from_secs(8), call).await.unwrap().unwrap();
        assert_eq!((&out["ok"], &out["cancelled"]), (&json!(false), &json!(true)), "{out}");
    }
    app.db.run(|c| {
        let get = |sql: &str| c.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap();
        assert_eq!(get("SELECT content FROM messages WHERE id = 'm1'").matches(r#""status":"cancelled""#).count(), 2);
        assert_eq!(get("SELECT status FROM messages WHERE thread_id = 'dich' AND role = 'assistant'"), "cancelled");
        Ok(())
    }).await.unwrap();
}
