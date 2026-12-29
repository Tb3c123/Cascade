//! 0.42.0 (C4): lượt tự động chỉ đọc khi đi vắng, kế hoạch giữ riêng, duyệt/bỏ kế hoạch.
#![cfg(unix)]
#[allow(dead_code)]
mod common;
#[allow(dead_code)]
mod away_rig;

use away_rig::{call, rig, wait};
use axum::http::StatusCode;
use cascade_server::runner::{claude, RunSpec};
use common::new_test_app;
use serde_json::json;

#[test]
fn strict_args_block_everything_but_reading() {
    let app = new_test_app();
    let mut spec = RunSpec {
        thread_id: "t".into(), workspace_id: Some("cascade".into()), cli: "claude".into(), model: String::new(), effort: String::new(),
        execution_mode: "auto".into(), cwd: "/tmp".into(), attach_shared_dir: true, native_session_id: None,
        thread_title: "T".into(), prompt: "x".into(), ephemeral: false, bwrap_ready: false, dispatch_depth: 0,
        internal_token: "bi-mat".into(), run_id: "r".into(), message_id: "m".into(), strict_read_only: true,
    };
    spec.restrict(true);
    let args = claude::build_args(&app.config, &spec).join(" ");
    for want in ["--restricted", "--tools Read,Grep,Glob", "--setting-sources user", "--strict-mcp-config",
        r#"--mcp-config {"mcpServers":{}}"#, "--permission-mode plan"] {
        assert!(args.contains(want), "thiếu {want}: {args}");
    }
    assert_eq!(args.matches("--mcp-config").count(), 1);
    assert!(!args.contains("--add-dir") && !args.contains("--permission-mode auto"), "{args}");
    spec.cli = "codex".into();
    assert!(cascade_server::runner::build_command(&app.config, &spec).is_err());
}

#[tokio::test]
async fn plan_stays_local_until_owner_approves() {
    let m = rig().await;
    let sent = m.ping("sửa tiêu đề").await;
    let msg = wait(&m, &sent, |x| x["hold"] == "plan_ready").await;
    assert_eq!(msg["ping_status"], "acked");
    let all = m.messages().await;
    assert_eq!(all.as_array().unwrap().len(), 1, "không tin nào được gửi ra phòng: {all}");
    assert!(!all.to_string().contains("BI-MAT-KE-HOACH"));
    let seen = std::fs::read_to_string(&m.dump).unwrap();
    assert!(seen.contains("--restricted") && !seen.contains("push") && !seen.contains("[Cascade Context]"), "{seen}");
    let (_, bell) = call(&m.r, "GET", "/api/notifications", &m.host, json!({})).await;
    assert!(bell.to_string().contains("Kế hoạch chờ duyệt") && !bell.to_string().contains("AI hoàn tất"), "{bell}");

    let (_, plans) = call(&m.r, "GET", "/api/rooms/local/plans", &m.host, json!({})).await;
    let url = format!("/api/rooms/local/pings/{sent}/continue");
    let wrong = call(&m.r, "POST", &url, &m.host, json!({ "plan_hash": "sai" })).await;
    assert_eq!(wrong.0, StatusCode::CONFLICT, "{}", wrong.1);
    assert_eq!(call(&m.r, "POST", &url, &m.peer, json!({})).await.0, StatusCode::UNAUTHORIZED);
    let body = json!({ "plan_hash": plans["items"][0]["plan_hash"], "execution_mode": "turbo" });
    assert_eq!(call(&m.r, "POST", &url, &m.host, body.clone()).await.0, StatusCode::BAD_REQUEST);
    let body = json!({ "plan_hash": body["plan_hash"], "execution_mode": "edit" });
    let (status, out) = call(&m.r, "POST", &url, &m.host, body).await;
    assert_eq!((status, &out["thread_id"]), (StatusCode::CREATED, &plans["items"][0]["thread_id"]), "{out}");
    wait(&m, &sent, |x| x["ping_status"] == "replied").await;
    let all = m.messages().await;
    let result = all.as_array().unwrap().iter().find(|x| x["reply_to_id"] == sent.as_str()).unwrap();
    assert_eq!(result["target_member_id"], "");
}

#[tokio::test]
async fn write_is_flagged_twice_pauses_and_discard_closes() {
    let m = rig().await;
    let ok = m.ping("việc một").await;
    wait(&m, &ok, |x| x["hold"] == "plan_ready").await;
    let url = format!("/api/rooms/local/pings/{ok}/discard");
    assert_eq!(call(&m.r, "POST", &url, &m.host, json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(call(&m.r, "POST", &url, &m.host, json!({})).await.0, StatusCode::NOT_FOUND);
    wait(&m, &ok, |x| x["hold"] == "stopped" && x["ping_status"] == "acked").await;

    for n in ["GHI-TEP một", "GHI-TEP hai"] {
        let bad = m.ping(n).await;
        wait(&m, &bad, |x| x["hold"] == "stopped").await;
    }
    let (_, policy) = call(&m.r, "GET", "/api/rooms/local/ai-policy", &m.host, json!({})).await;
    assert_eq!((policy["policy"]["paused"].as_bool(), policy["policy"]["fail_streak"].as_i64()), (Some(true), Some(2)), "{policy}");
    assert_eq!(m.messages().await.as_array().unwrap().len(), 3, "lỗi cũng không gửi gì ra phòng");
}

#[tokio::test]
async fn ping_during_room_halt_is_never_run_later() {
    let m = rig().await;
    let halt = format!("{}/ai-halt", m.base);
    call(&m.r, "POST", &halt, &m.peer, json!({})).await;
    let sent = m.ping("lúc đang dừng").await;
    for _ in 0..100 {
        let n: i64 = m.app.db.run(|c| Ok(c.query_row("SELECT COUNT(*) FROM team_ai_ledger WHERE state = 'skipped'", [], |r| r.get(0)).unwrap())).await.unwrap();
        if n == 1 { break; }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    call(&m.r, "DELETE", &halt, &m.host, json!({})).await;
    let next = m.ping("sau khi bỏ dừng").await;
    wait(&m, &next, |x| x["hold"] == "plan_ready").await;
    let all = m.messages().await;
    let old = all.as_array().unwrap().iter().find(|x| x["id"] == sent.as_str()).unwrap().clone();
    assert_eq!((old["ping_status"].as_str(), old["hold"].as_str()), (Some("sent"), Some("")), "{old}");
}
