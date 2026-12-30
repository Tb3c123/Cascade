//! Dừng riêng một worker, chờ tiếp lời gọi đồng bộ quá giờ, và diệt cả tiến trình cháu đã `setsid`.
mod common;
mod delegate_rig;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use cascade_server::runner::{process::run_cli_process, RunSpec};
use common::{new_test_app, send, setup_active_session};
use delegate_rig::{rig, Rig};
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, time::{Duration, Instant}};
use tokio::sync::{mpsc, watch};

async fn stop(r: &Rig, (cookie, csrf): (&str, &str), thread: &str, worker: &str) -> (StatusCode, Value) {
    let req = Request::post(format!("/api/threads/{thread}/workers/{worker}/stop"))
        .header(header::COOKIE, cookie).header("x-csrf-token", csrf).body(Body::empty()).unwrap();
    let (code, _, out) = send(&r.router, req).await;
    (code, out)
}

#[tokio::test]
async fn stops_one_worker_and_leaves_lead_and_siblings_running() {
    let r = rig().await;
    let (cookie, csrf, _) = setup_active_session(&r.router).await;
    let auth = (cookie.as_str(), csrf.as_str());
    let (a, wa) = r.start(json!({ "scope": [] })).await;
    let (b, wb) = r.start(json!({ "scope": [] })).await;
    r.until_spawned(2).await;
    assert_eq!(stop(&r, ("", ""), "goc", &wa).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(stop(&r, (&cookie, "sai"), "goc", &wa).await.0, StatusCode::FORBIDDEN);
    assert_eq!(stop(&r, auth, "dich", &wa).await.0, StatusCode::NOT_FOUND, "worker của chat khác");
    assert_eq!(stop(&r, auth, "goc", "w-la").await.0, StatusCode::NOT_FOUND);
    let (code, out) = stop(&r, auth, "goc", &wa).await;
    assert_eq!((code, out), (StatusCode::OK, json!({ "ok": true, "worker_id": wa, "stopped": true })));
    assert_eq!((&r.card(&wa)["status"], &r.card(&wb)["status"]), (&json!("cancelled"), &json!("running")));
    assert!(!r.st.runs.get("r").unwrap().is_cancelled());
    r.open_gate();
    let jobs = r.wait(&[&a, &b]).await;
    assert_eq!((&jobs[0]["status"], &jobs[1]["status"]), (&json!("cancelled"), &json!("done")));
    assert_eq!(stop(&r, auth, "goc", &wb).await.1["stopped"], false, "đã xong thì không còn gì để dừng");
}

#[tokio::test]
async fn sync_call_over_its_limit_returns_a_job_that_can_be_awaited_or_stopped() {
    let r = rig().await;
    let (cookie, csrf, _) = setup_active_session(&r.router).await;
    let (code, out) = r.delegate(json!({ "async": false, "wait_secs": 1 })).await;
    assert_eq!((code, &out["status"]), (StatusCode::OK, &json!("running")), "{out}");
    let (job, worker) = (out["job_id"].as_str().unwrap(), out["worker_id"].as_str().unwrap());
    assert_eq!(r.card(worker)["status"], "running");
    assert_eq!(stop(&r, (&cookie, &csrf), "goc", worker).await.1["stopped"], true);
    let done = r.wait(&[job]).await.remove(0);
    assert_eq!((&done["status"], &done["ok"], &done["cancelled"]), (&json!("cancelled"), &json!(false), &json!(true)));
}

fn spec(cwd: &Path) -> RunSpec {
    RunSpec {
        thread_id: "t".into(), workspace_id: None, cli: "claude".into(), model: "sonnet".into(), effort: "low".into(),
        execution_mode: "auto".into(), cwd: cwd.into(), attach_shared_dir: false, native_session_id: None,
        thread_title: "x".into(), prompt: "x".into(), ephemeral: true, bwrap_ready: false, dispatch_depth: 1,
        internal_token: String::new(), run_id: String::new(), message_id: String::new(), strict_read_only: false,
    }
}

fn alive(pid: &str) -> bool {
    fs::read_to_string(format!("/proc/{}/stat", pid.trim())).is_ok_and(|s| !s.contains(") Z "))
}

/// `chau`: cháu `setsid` còn cha, bỏ qua SIGTERM. `lot`: đã tách hẳn khỏi cây nhưng vẫn giữ stdout.
#[tokio::test]
async fn stop_kills_setsid_grandchildren_and_never_waits_for_a_held_pipe() {
    let app = new_test_app();
    let (bin, dir) = (app.root.join("claude-cay"), app.root.display().to_string());
    fs::write(&bin, format!("#!/bin/sh\nsetsid sh -c 'trap \"\" TERM; echo $$ > {dir}/chau; while :; do sleep 0.2; done' &\n\
        (setsid sh -c 'echo $$ > {dir}/lot; sleep 9' &)\nwait\n")).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    let (tx, rx) = watch::channel(false);
    let (sig_tx, _sig_rx) = mpsc::unbounded_channel();
    let spec = spec(&app.root);
    let run = tokio::spawn(async move { run_cli_process(&cfg, &spec, rx, sig_tx).await.unwrap() });
    let read = |name: &str| fs::read_to_string(app.root.join(name)).unwrap_or_default();
    while read("chau").is_empty() || read("lot").is_empty() { tokio::time::sleep(Duration::from_millis(20)).await; }
    let begun = Instant::now();
    tx.send(true).unwrap();
    assert!(run.await.unwrap().cancelled);
    assert!(begun.elapsed() < Duration::from_secs(5), "kẹt vì stdout còn bị giữ: {:?}", begun.elapsed());
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!alive(&read("chau")), "cháu setsid còn sống");
}
