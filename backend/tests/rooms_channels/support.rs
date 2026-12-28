//! Dựng phòng có Host, một Member và CLI giả cho test nhiều kênh.
use crate::common::{send, setup_active_session, TestApp};
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use cascade_server::api::build_router;
use cascade_server::state::AppState;
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

pub type Auth = Vec<(&'static str, String)>;

pub async fn call(app: &Router, method: &str, url: &str, auth: &Auth, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, "application/json");
    for (k, v) in auth { b = b.header(*k, v); }
    let (st, _, out) = send(app, b.body(Body::from(body.to_string())).unwrap()).await;
    (st, out)
}

pub struct Room { pub r: Router, pub st: AppState, pub id: String, pub base: String, pub host: Auth, pub peer: Auth, pub me: String, pub main: Value }

impl Room {
    pub async fn host(&self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        call(&self.r, method, &format!("{}/{path}", self.base), &self.host, body).await
    }
    pub async fn channel(&self, name: &str) -> Value {
        self.host("POST", "channels", json!({ "name": name })).await.1["id"].clone()
    }
    pub async fn say(&self, body: Value) -> Value {
        let (st, out) = self.host("POST", "messages", body).await;
        assert_eq!(st, StatusCode::CREATED, "{out}");
        out
    }
    pub async fn archive(&self, id: &Value, on: bool) -> (StatusCode, Value) {
        self.host("PATCH", &format!("channels/{}", id.as_str().unwrap()), json!({ "archived": on })).await
    }
    /// Đợi tin báo kết quả thứ `nth` (đếm từ 0) và trả nó.
    pub async fn result(&self, nth: usize) -> Value {
        for _ in 0..200 {
            let all = self.host("GET", "messages?limit=500", json!({})).await.1;
            let done = |m: &&Value| m["body"].as_str().unwrap().contains(" làm xong");
            if let Some(m) = all["messages"].as_array().unwrap().iter().filter(done).nth(nth) { return m.clone(); }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("không thấy kết quả lượt chạy");
    }
}

/// CLI giả: chờ tệp `gate` biến mất rồi xong; có tệp `fail` thì lỗi.
pub async fn room(app: &TestApp) -> Room {
    let bin = app.root.join("claude-bin");
    let script = format!("#!/bin/sh\n[ \"$1\" = auth ] && exit 0\nwhile [ -f {0}/gate ]; do sleep 0.05; done\n[ -f {0}/fail ] && exit 1\necho '{{\"type\":\"result\"}}'\n", app.root.display());
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = app.config.clone();
    cfg.claude_bin = bin.to_string_lossy().into_owned();
    let st = AppState::new(cfg, app.db.clone());
    let r = build_router(st.clone());
    let (cookie, csrf, _) = setup_active_session(&r).await;
    let host: Auth = vec![("cookie", cookie), ("x-csrf-token", csrf)];
    let (_, snap) = call(&r, "POST", "/api/rooms", &host, json!({ "name": "Wedding" })).await;
    assert_eq!(snap["features"], json!(["attachments", "channels"]));
    let id = snap["room"]["id"].as_str().unwrap().to_string();
    let base = format!("/api/rooms/{id}");
    let who = json!({ "invite_code": snap["room"]["invite_code"], "display_name": "Minh", "device_label": "Mac" });
    let (_, joined) = call(&r, "POST", &format!("{base}/join"), &vec![], who).await;
    let peer: Auth = vec![("authorization", format!("Bearer {}", joined["peer_token"].as_str().unwrap()))];
    let me = snap["members"][0]["id"].as_str().unwrap().to_string();
    Room { r, st, id, base, host, peer, me, main: snap["channels"][0]["id"].clone() }
}
