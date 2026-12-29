//! 0.42.0 (C4): máy Member đi vắng tự lập kế hoạch; Host chỉ thấy `hold`, dừng cả phòng thì không chạy.
#![cfg(unix)]
#[allow(dead_code)]
mod common;
#[allow(dead_code)]
mod away_rig;

use away_rig::{call, rig, wait};
use axum::http::StatusCode;
use cascade_server::rooms::peer_runtime::poller::poll_once;
use serde_json::json;

#[tokio::test]
async fn member_plans_locally_and_host_only_sees_hold() {
    if std::process::Command::new("python3").arg("-V").output().is_err() {
        return eprintln!("BỎ QUA: máy không có python3 nên không gọi được Host.");
    }
    std::env::set_var("CASCADE_ALLOW_HTTP_PEER", "1");
    let (hub, me) = (rig().await, rig().await);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host_url = format!("http://{}", listener.local_addr().unwrap());
    let served = hub.r.clone();
    tokio::spawn(async move { axum::serve(listener, served).await });
    // Host của phòng này không tự chạy gì.
    call(&hub.r, "PUT", "/api/rooms/local/ai-policy", &hub.host, json!({ "presence": "online" })).await;
    let who = json!({ "invite_code": call(&hub.r, "POST", &format!("{}/invite", hub.base), &hub.host, json!({})).await.1["invite_code"],
        "display_name": "An", "device_label": "PC" });
    let (_, joined) = call(&hub.r, "POST", &format!("{}/join", hub.base), &vec![], who).await;
    let join = json!({ "host_url": host_url, "room_id": hub.base.rsplit('/').next(), "room_name": "Wedding",
        "member_id": joined["member_id"], "peer_token": joined["peer_token"], "display_name": "An", "device_label": "PC",
        "local_workspace_id": "cascade" });
    assert_eq!(call(&me.r, "POST", "/api/rooms/joined", &me.host, join).await.0, StatusCode::CREATED);

    let st = cascade_server::state::AppState::new({ let mut c = me.app.config.clone(); c.claude_bin = me.app.root.join("claude-bin").to_string_lossy().into_owned(); c }, me.app.db.clone());
    let msg = json!({ "body": "làm giúp", "target_member_id": joined["member_id"], "target_kind": "ai" });
    let (_, sent) = call(&hub.r, "POST", &format!("{}/messages", hub.base), &hub.host, msg).await;
    let id = sent["id"].as_str().unwrap();
    poll_once(&st).await.unwrap();
    wait(&hub, id, |x| x["hold"] == "plan_ready" && x["ping_status"] == "acked").await;
    assert!(!hub.messages().await.to_string().contains("BI-MAT-KE-HOACH"));
    let (_, plans) = call(&me.r, "GET", "/api/rooms/local/plans", &me.host, json!({})).await;
    assert_eq!(plans["items"][0]["msg_id"], id, "{plans}");

    let url = format!("/api/rooms/local/pings/{id}/continue");
    let body = json!({ "plan_hash": plans["items"][0]["plan_hash"] });
    let (status, out) = call(&me.r, "POST", &url, &me.host, body).await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    wait(&hub, id, |x| x["ping_status"] == "replied").await;

    call(&hub.r, "POST", &format!("{}/ai-halt", hub.base), &hub.host, json!({})).await;
    let msg = json!({ "body": "đừng chạy", "target_member_id": joined["member_id"], "target_kind": "ai" });
    call(&hub.r, "POST", &format!("{}/messages", hub.base), &hub.host, msg).await;
    poll_once(&st).await.unwrap();
    for _ in 0..100 {
        let n: i64 = me.app.db.run(|c| Ok(c.query_row("SELECT COUNT(*) FROM team_ai_ledger WHERE state = 'skipped'", [], |r| r.get(0)).unwrap())).await.unwrap();
        if n == 1 { return; }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("ping lúc phòng dừng phải bị đánh dấu bỏ qua");
}
