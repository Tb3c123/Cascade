//! Hàm dùng chung cho các test dự án theo phòng.
use super::common::{send, setup_active_session};
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::rooms::git_target::GitTarget;
use serde_json::{json, Value};

pub const REPO: &str = "https://github.com/org/wedding.git";

pub type Auth = Vec<(&'static str, String)>;

pub struct Team {
    pub room_id: String,
    pub base: String,
    pub host: Auth,
    pub peer: Auth,
}

pub async fn call(app: &Router, method: &str, url: &str, auth: &Auth, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, "application/json");
    for (k, v) in auth { b = b.header(*k, v); }
    let (st, _, out) = send(app, b.body(Body::from(body.to_string())).unwrap()).await;
    (st, out)
}

pub fn id(v: &Value) -> String {
    v["id"].as_str().unwrap_or_else(|| panic!("thiếu id: {v}")).to_string()
}

/// Phòng có Host gắn thư mục `homenas` và một Member.
pub async fn room(r: &Router) -> Team {
    let (cookie, csrf, _) = setup_active_session(r).await;
    let host: Auth = vec![("cookie", cookie), ("x-csrf-token", csrf)];
    let (_, snap) = call(r, "POST", "/api/rooms", &host, json!({ "name": "Wedding", "workspace_id": "homenas" })).await;
    assert_eq!(snap["room"]["workspace_id"], "homenas", "Host vẫn thấy thư mục của mình: {snap}");
    let room_id = id(&snap["room"]);
    let base = format!("/api/rooms/{room_id}");
    let who = json!({ "invite_code": snap["room"]["invite_code"], "display_name": "Minh", "device_label": "Mac" });
    let (_, j) = call(r, "POST", &format!("{base}/join"), &vec![], who).await;
    assert_eq!(j["snapshot"]["room"]["workspace_id"], Value::Null, "{j}");
    let peer = vec![("authorization", format!("Bearer {}", j["peer_token"].as_str().unwrap()))];
    Team { room_id, base, host, peer }
}

pub async fn project(r: &Router, t: &Team, name: &str) -> String {
    let (st, out) = call(r, "POST", &format!("{}/projects", t.base), &t.host, json!({ "name": name, "git_repo_url": REPO })).await;
    assert_eq!(st, StatusCode::CREATED, "{out}");
    id(&out)
}

pub async fn issue(r: &Router, t: &Team, project_id: &str) -> Value {
    let body = json!({ "title": "Sửa form", "project_id": project_id });
    let (st, out) = call(r, "POST", &format!("{}/issues", t.base), &t.host, body).await;
    assert_eq!(st, StatusCode::CREATED, "{out}");
    out
}

pub fn claim_url(t: &Team, issue: &Value) -> String {
    format!("{}/issues/{}/self-claim", t.base, id(issue))
}

/// Hash mà máy nhận tính từ bản đang xem.
pub fn issue_hash(t: &Team, issue: &Value, git: &GitTarget) -> String {
    let field = |k: &str| issue[k].as_str().unwrap_or("");
    git.content_hash("issue", &t.room_id, &id(issue), field("title"), field("description"), field("project_id"))
}

pub async fn status_of(r: &Router, t: &Team, issue: &Value) -> String {
    let (_, all) = call(r, "GET", &format!("{}/issues", t.base), &t.host, json!({})).await;
    let found = all["issues"].as_array().unwrap().iter().find(|i| i["id"] == issue["id"]).unwrap();
    found["status"].as_str().unwrap().to_string()
}
