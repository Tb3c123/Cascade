//! Teams Chat: ảnh đính kèm — tải lên/xuống, quyền truy cập, gắn vào tin, hạn mức và dọn tệp.
#[allow(dead_code)]
mod common;

use axum::body::Body;
use axum::http::{header, HeaderMap, Request, StatusCode};
use common::{new_test_app, send, setup_active_session, TestApp};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

type Auth = Vec<(&'static str, String)>;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89";

fn request(method: &str, url: &str, auth: &Auth, body: Vec<u8>, kind: &str) -> Request<Body> {
    let mut b = Request::builder().method(method).uri(url).header(header::CONTENT_TYPE, kind);
    for (k, v) in auth { b = b.header(*k, v); }
    b.body(Body::from(body)).unwrap()
}

async fn call(app: &TestApp, method: &str, url: &str, auth: &Auth, body: Value) -> (StatusCode, Value) {
    let (st, _, out) = send(&app.router, request(method, url, auth, body.to_string().into(), "application/json")).await;
    (st, out)
}

async fn upload(app: &TestApp, base: &str, auth: &Auth, bytes: &[u8]) -> (StatusCode, Value) {
    let req = request("POST", &format!("{base}/attachments"), auth, bytes.to_vec(), "image/png");
    let (st, _, out) = send(&app.router, req).await;
    (st, out)
}

async fn fetch(app: &TestApp, base: &str, auth: &Auth, id: &Value) -> (StatusCode, HeaderMap, Vec<u8>) {
    let url = format!("{base}/attachments/{}", id.as_str().unwrap());
    let res = app.router.clone().oneshot(request("GET", &url, auth, vec![], "text/plain")).await.unwrap();
    let (st, headers) = (res.status(), res.headers().clone());
    (st, headers, res.into_body().collect().await.unwrap().to_bytes().to_vec())
}

async fn join(app: &TestApp, base: &str, code: &Value) -> (Value, Auth) {
    let who = json!({ "invite_code": code, "display_name": "Minh", "device_label": "Mac" });
    let (_, j) = call(app, "POST", &format!("{base}/join"), &vec![], who).await;
    (j["member_id"].clone(), vec![("authorization", format!("Bearer {}", j["peer_token"].as_str().unwrap()))])
}

async fn room(app: &TestApp, host: &Auth) -> (String, String, Value) {
    let (_, snap) = call(app, "POST", "/api/rooms", host, json!({ "name": "Wedding" })).await;
    assert_eq!(snap["features"], json!(["attachments", "channels"]));
    let id = snap["room"]["id"].as_str().unwrap().to_string();
    (format!("/api/rooms/{id}"), id, snap["room"]["invite_code"].clone())
}

async fn host(app: &TestApp) -> Auth {
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    vec![("cookie", cookie), ("x-csrf-token", csrf)]
}

#[tokio::test]
async fn upload_download_and_access_control() {
    let app = new_test_app();
    let host = host(&app).await;
    let (base, _, code) = room(&app, &host).await;
    let (mid, peer) = join(&app, &base, &code).await;
    let (st, a) = upload(&app, &base, &peer, PNG).await;
    assert_eq!((st, a["media_type"].as_str(), a["size_bytes"].as_u64()), (StatusCode::CREATED, Some("image/png"), Some(PNG.len() as u64)), "{a}");
    let (st, h, bytes) = fetch(&app, &base, &peer, &a["id"]).await;
    assert_eq!((st, bytes.as_slice()), (StatusCode::OK, PNG));
    assert_eq!((h["content-type"].to_str().unwrap(), h["x-content-type-options"].to_str().unwrap()), ("image/png", "nosniff"));
    assert_eq!((h["content-disposition"].to_str().unwrap(), h["content-security-policy"].to_str().unwrap()), ("inline", "default-src 'none'; sandbox"));
    assert_eq!(h["cache-control"], "private, max-age=86400, immutable");
    assert_eq!(h["access-control-allow-origin"], "*");
    assert_eq!(fetch(&app, &base, &host, &a["id"]).await.0, StatusCode::OK);

    for (bad, why) in [(&b"<svg xmlns='http://www.w3.org/2000/svg'/>"[..], "svg"), (b"GIF89a....", "gif"), (b"", "rỗng")] {
        assert_eq!(upload(&app, &base, &peer, bad).await.0, StatusCode::BAD_REQUEST, "{why}");
    }
    assert_eq!(upload(&app, &base, &peer, &[0xFF, 0xD8, 0xFF, 0xE0]).await.1["media_type"], "image/jpeg");
    assert_eq!(upload(&app, &base, &peer, b"RIFF\x04\0\0\0WEBPVP8 ").await.1["media_type"], "image/webp");
    let mut big = PNG.to_vec();
    big.resize(5 * 1024 * 1024 + 1, 0);
    assert_eq!(upload(&app, &base, &peer, &big).await.0, StatusCode::PAYLOAD_TOO_LARGE);

    let (other, _, other_code) = room(&app, &host).await;
    let (_, outsider) = join(&app, &other, &other_code).await;
    assert_eq!(fetch(&app, &base, &outsider, &a["id"]).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(fetch(&app, &other, &outsider, &a["id"]).await.0, StatusCode::NOT_FOUND);
    let revoke = format!("{base}/members/{}", mid.as_str().unwrap());
    assert_eq!(call(&app, "DELETE", &revoke, &host, json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(fetch(&app, &base, &peer, &a["id"]).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn bind_to_message_quota_and_cleanup() {
    let app = new_test_app();
    let host = host(&app).await;
    let (base, id, code) = room(&app, &host).await;
    let (mid, peer) = join(&app, &base, &code).await;
    let msgs = format!("{base}/messages");
    let a = upload(&app, &base, &host, PNG).await.1["id"].clone();
    let theirs = upload(&app, &base, &peer, PNG).await.1["id"].clone();
    for bad in [json!({ "body": "x", "attachment_ids": [a, theirs] }), json!({ "attachment_ids": [a, a] }),
        json!({ "attachment_ids": [a], "target_member_id": mid }), json!({ "body": "x", "attachment_ids": [a, a, a, a, a] })] {
        assert_eq!(call(&app, "POST", &msgs, &host, bad.clone()).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
    let (st, ping) = call(&app, "POST", &msgs, &host, json!({ "body": "Xem ảnh", "target_member_id": mid, "attachment_ids": [a] })).await;
    assert_eq!((st, ping["seq"].as_i64(), &ping["attachments"][0]["id"]), (StatusCode::CREATED, Some(1), &a), "tin lỗi không được lưu: {ping}");
    assert_eq!(call(&app, "POST", &msgs, &host, json!({ "attachment_ids": [a] })).await.0, StatusCode::BAD_REQUEST);
    let status = format!("{msgs}/{}/status", ping["id"].as_str().unwrap());
    let acked = call(&app, "PATCH", &status, &peer, json!({ "ping_status": "acked" })).await.1;
    assert_eq!(acked["attachments"], ping["attachments"], "{acked}");
    let (st, only) = call(&app, "POST", &msgs, &peer, json!({ "attachment_ids": [theirs], "reply_to_id": ping["id"] })).await;
    assert_eq!((st, only["body"].as_str()), (StatusCode::CREATED, Some("")), "{only}");
    for url in [format!("{msgs}?after_seq=0"), format!("{base}/snapshot")] {
        let out = call(&app, "GET", &url, &peer, json!({})).await.1;
        assert_eq!((&out["messages"][0]["attachments"][0]["id"], &out["messages"][1]["attachments"][0]["id"]), (&a, &theirs), "{url}");
    }

    // Ảnh mồ côi quá 24h bị dọn ở lần tải kế tiếp; phòng đầy 200 MB thì từ chối.
    let stale = upload(&app, &base, &peer, PNG).await.1["id"].clone();
    let dir = app.config.data_dir.join("room_attachments").join(&id);
    let file = dir.join(format!("{}.png", stale.as_str().unwrap()));
    assert!(file.exists());
    app.db.run(|c| { c.execute("UPDATE team_attachments SET created_at = 0", []).unwrap(); Ok(()) }).await.unwrap();
    upload(&app, &base, &peer, PNG).await;
    assert!(!file.exists());
    assert_eq!(fetch(&app, &base, &peer, &stale).await.0, StatusCode::NOT_FOUND);
    assert_eq!(fetch(&app, &base, &peer, &a).await.0, StatusCode::OK, "ảnh đã gắn tin không bị dọn");
    app.db.run(|c| { c.execute("UPDATE team_attachments SET size_bytes = 104857600 WHERE message_id != ''", []).unwrap(); Ok(()) }).await.unwrap();
    assert_eq!(upload(&app, &base, &peer, PNG).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(call(&app, "DELETE", &base, &host, json!({})).await.0, StatusCode::NO_CONTENT);
    assert!(!dir.exists(), "xóa phòng phải xóa thư mục ảnh");
}
