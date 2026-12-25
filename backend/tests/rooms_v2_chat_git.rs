//! Teams v2: Git Target, `@ping`/rep theo `seq`, và tự nhận Issue không cần Agent.
#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use common::{new_test_app, send, setup_active_session};
use serde_json::{json, Value};

type Auth = Vec<(&'static str, String)>;

async fn call(app: &Router, method: &str, url: &str, auth: &Auth, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, "application/json");
    for (k, v) in auth { b = b.header(*k, v); }
    let (st, _, out) = send(app, b.body(Body::from(body.to_string())).unwrap()).await;
    (st, out)
}

async fn join(r: &Router, base: &str, code: &Value, name: &str) -> (Value, Auth) {
    let who = json!({ "invite_code": code, "display_name": name, "device_label": "Mac" });
    let (_, j) = call(r, "POST", &format!("{base}/join"), &vec![], who).await;
    let auth = vec![("authorization", format!("Bearer {}", j["peer_token"].as_str().unwrap()))];
    (j["member_id"].clone(), auth)
}

async fn room(r: &Router) -> (String, Auth, Value) {
    let (cookie, csrf, _) = setup_active_session(r).await;
    let host: Auth = vec![("cookie", cookie), ("x-csrf-token", csrf)];
    let (_, snap) = call(r, "POST", "/api/rooms", &host, json!({ "name": "Wedding" })).await;
    let base = format!("/api/rooms/{}", snap["room"]["id"].as_str().unwrap());
    (base, host, snap["room"]["invite_code"].clone())
}

#[tokio::test]
async fn only_host_edits_git_target() {
    let app = new_test_app();
    let r = &app.router;
    let (base, host, code) = room(r).await;
    let (_, peer) = join(r, &base, &code, "Minh").await;
    let url = format!("{base}/git");
    let body = json!({ "git_repo_url": "https://user:bi-mat@github.com/org/wedding.git", "git_base_branch": "dev", "git_push_mode": "pr" });
    assert_eq!(call(r, "PATCH", &url, &peer, body.clone()).await.0, StatusCode::FORBIDDEN);
    let (st, out) = call(r, "PATCH", &url, &host, body).await;
    assert_eq!(st, StatusCode::OK, "{out}");
    assert_eq!(out["git_repo_url"], "https://github.com/org/wedding.git", "phải bỏ token khỏi URL");
    assert_eq!((out["git_base_branch"].as_str(), out["git_push_mode"].as_str()), (Some("dev"), Some("pr")));
    for bad in [json!({ "git_push_mode": "force" }), json!({ "git_base_branch": "-x" }), json!({ "git_repo_url": "ext::sh -c id" })] {
        assert_eq!(call(r, "PATCH", &url, &host, bad.clone()).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
}

#[tokio::test]
async fn ping_is_acked_then_replied() {
    let app = new_test_app();
    let r = &app.router;
    let (base, host, code) = room(r).await;
    let (mac, peer) = join(r, &base, &code, "Minh").await;
    let (_, other) = join(r, &base, &code, "Lan").await;
    let msgs = format!("{base}/messages");
    let (st, ping) = call(r, "POST", &msgs, &host, json!({ "channel_id": "", "body": "Sửa form", "target_member_id": mac })).await;
    assert_eq!((st, ping["seq"].as_i64(), ping["ping_status"].as_str()), (StatusCode::CREATED, Some(1), Some("sent")), "{ping}");
    let list = call(r, "GET", &format!("{msgs}?after_seq=0"), &peer, json!({})).await.1;
    assert_eq!((list["latest_seq"].as_i64(), list["messages"][0]["ping_status"].as_str()), (Some(1), Some("sent")), "{list}");

    let status = format!("{msgs}/{}/status", ping["id"].as_str().unwrap());
    let acked = json!({ "ping_status": "acked" });
    assert_eq!(call(r, "PATCH", &status, &other, acked.clone()).await.0, StatusCode::FORBIDDEN);
    assert_eq!(call(r, "PATCH", &status, &peer, acked.clone()).await.1["ping_status"], "acked");

    let reply = json!({ "channel_id": "", "body": "Xong", "reply_to_id": ping["id"], "commit_sha": "8a4f2c1" });
    assert_eq!(call(r, "POST", &msgs, &peer, reply).await.1["seq"], 2);
    let list = call(r, "GET", &format!("{msgs}?after_seq=0"), &host, json!({})).await.1;
    assert_eq!(list["messages"][0]["ping_status"], "replied", "{list}");
    // Đã trả lời thì không lùi trạng thái.
    assert_eq!(call(r, "PATCH", &status, &peer, acked).await.1["ping_status"], "replied");
    let tail = call(r, "GET", &format!("{msgs}?after_seq=1"), &peer, json!({})).await.1;
    assert_eq!(tail["messages"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn second_self_claim_conflicts() {
    let app = new_test_app();
    let r = &app.router;
    let (base, host, code) = room(r).await;
    let (mac, peer) = join(r, &base, &code, "Minh").await;
    let (_, other) = join(r, &base, &code, "Lan").await;
    let (_, issue) = call(r, "POST", &format!("{base}/issues"), &host, json!({ "title": "Tối ưu ảnh" })).await;
    let url = format!("{base}/issues/{}/self-claim", issue["id"].as_str().unwrap());
    let (st, won) = call(r, "POST", &url, &peer, json!({})).await;
    assert_eq!(st, StatusCode::CREATED, "{won}");
    assert_eq!((won["issue"]["status"].as_str(), &won["issue"]["assignee_member_id"]), (Some("in_progress"), &mac));
    assert_eq!((won["run"]["status"].as_str(), won["run"]["agent_id"].as_str()), (Some("running"), Some("")));
    assert!(won["run"]["lease_until"].is_i64(), "{won}");
    assert_eq!(call(r, "POST", &url, &other, json!({})).await.0, StatusCode::CONFLICT);
    // Chỉ máy đã nhận mới báo được tiến độ.
    let progress = format!("{base}/runs/{}/progress", won["run"]["id"].as_str().unwrap());
    assert_eq!(call(r, "POST", &progress, &other, json!({ "progress": [] })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(call(r, "POST", &progress, &peer, json!({ "progress": [] })).await.0, StatusCode::OK);
}
