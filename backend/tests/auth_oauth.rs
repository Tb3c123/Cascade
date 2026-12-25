//! Luồng GitHub Device Flow và Google OAuth với dịch vụ ngoài giả (thay `python3` qua CASCADE_PYTHON).
mod common;

use axum::body::Body;
use axum::http::{header, HeaderMap, Request, StatusCode};
use axum::Router;
use common::{cookie_val, new_test_app, send, setup_active_session};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;

/// Trả JSON theo URL nhận qua stdin; danh tính trả về đọc từ tệp `sub` để test đổi được.
const FAKE: &str = r#"#!/bin/sh
in=$(cat); sub=$(cat "$(dirname "$0")/sub")
case "$in" in
  *login/device/code*) b='{"device_code":"dc","user_code":"ABCD-1234","verification_uri":"https://github.com/login/device","interval":1,"expires_in":900}';;
  *api.github.com/user*) b="{\"id\":$sub,\"login\":\"po\",\"avatar_url\":\"https://a.test/x.png\"}";;
  *userinfo*) b="{\"sub\":\"$sub\",\"email\":\"po@example.com\"}";;
  *s3cret*oauth2.googleapis.com*|*login/oauth/access_token*) b='{"access_token":"tok"}';;
  *) b='{"error":"bad"}';;
esac
echo "{\"status\":200,\"body\":$b}"
"#;

async fn call(app: &Router, method: &str, path: &str, cookie: &str, csrf: &str, extra: &[(&str, &str)], body: Value) -> (StatusCode, HeaderMap, Value) {
    let mut req = Request::builder().method(method).uri(path).header(header::HOST, "localhost:8098")
        .header(header::CONTENT_TYPE, "application/json").header(header::COOKIE, cookie).header("x-csrf-token", csrf);
    for (k, v) in extra {
        req = req.header(*k, *v);
    }
    send(app, req.body(Body::from(body.to_string())).unwrap()).await
}

fn location(h: &HeaderMap) -> String {
    h[header::LOCATION].to_str().unwrap().to_string()
}

fn state_of(h: &HeaderMap) -> String {
    location(h).split("state=").nth(1).unwrap().to_string()
}

#[tokio::test]
async fn link_and_recover_with_github_and_google() {
    let app = new_test_app();
    let r = &app.router;
    let (fake, sub) = (app.root.join("fake.sh"), app.root.join("sub"));
    std::fs::write(&fake, FAKE).unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(&sub, "77").unwrap();
    std::env::set_var("CASCADE_PYTHON", &fake);
    let (cookie, csrf, _) = setup_active_session(r).await;
    let (c, t) = (cookie.as_str(), csrf.as_str());
    let (gh_start, gh_poll) = ("/api/auth/github/device/start", "/api/auth/github/device/poll");

    for cfg in [json!({ "provider": "github", "client_id": "gh" }), json!({ "provider": "google", "client_id": "gg", "client_secret": "s3cret" }),
        json!({ "provider": "google", "client_id": "gg" })] {
        assert_eq!(call(r, "PUT", "/api/auth/oauth/config", c, t, &[], cfg).await.0, StatusCode::OK);
    }
    let (_, _, sec) = call(r, "GET", "/api/auth/security", c, t, &[], Value::Null).await;
    assert_eq!(sec["oauth"], json!({ "github_client_id": "gh", "google_client_id": "gg", "google_has_secret": true }));
    assert!(!sec.to_string().contains("s3cret"));

    // GitHub: chưa đăng nhập không được liên kết; chưa liên kết không được khôi phục.
    assert_eq!(call(r, "POST", gh_start, "", "", &[], json!({ "mode": "link" })).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(r, "POST", gh_start, "", "", &[], json!({ "mode": "recover" })).await.0, StatusCode::BAD_REQUEST);
    let (_, _, d) = call(r, "POST", gh_start, c, t, &[], json!({ "mode": "link" })).await;
    assert_eq!(d["user_code"], "ABCD-1234");
    let id = json!({ "device_id": d["device_id"] });
    assert_eq!(call(r, "POST", gh_poll, "", "", &[], id.clone()).await.0, StatusCode::UNAUTHORIZED);
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let (_, _, done) = call(r, "POST", gh_poll, c, t, &[], id).await;
    assert_eq!((&done["status"], &done["linked"]["handle"]), (&json!("linked"), &json!("po")));
    for (who, want) in [("77", StatusCode::OK), ("88", StatusCode::FORBIDDEN)] {
        std::fs::write(&sub, who).unwrap();
        let (_, _, d) = call(r, "POST", gh_start, "", "", &[], json!({ "mode": "recover" })).await;
        let (st, hdr, _) = call(r, "POST", gh_poll, "", "", &[], json!({ "device_id": d["device_id"] })).await;
        assert_eq!((st, hdr.contains_key(header::SET_COOKIE)), (want, want == StatusCode::OK), "GitHub {who}");
    }

    // Google: trang lạ không được mở luồng liên kết.
    std::fs::write(&sub, "77").unwrap();
    let link = "/api/auth/google/start?mode=link";
    for h in [&[("sec-fetch-site", "cross-site")][..], &[]] {
        assert_eq!(call(r, "GET", link, c, "", h, Value::Null).await.0, StatusCode::FORBIDDEN);
    }
    let (st, hdr, _) = call(r, "GET", link, c, "", &[("sec-fetch-site", "same-origin")], Value::Null).await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    assert!(location(&hdr).contains("redirect_uri=http%3A%2F%2Flocalhost%3A8098%2Fapi%2Fauth%2Fgoogle%2Fcallback"));
    let back = format!("/api/auth/google/callback?code=x&state={}", state_of(&hdr));
    let jar = format!("{c}; {}", cookie_val(&hdr));
    assert_eq!(location(&call(r, "GET", &back, c, "", &[], Value::Null).await.1), "/?auth_error=google_state", "thiếu cookie nonce");
    assert_eq!(location(&call(r, "GET", &back, &jar, "", &[], Value::Null).await.1), "/?auth=google_linked");
    assert_eq!(location(&call(r, "GET", &back, &jar, "", &[], Value::Null).await.1), "/?auth_error=google_state", "phát lại");
    for (who, want) in [("77", "/?auth=google_recovered"), ("88", "/?auth_error=google_mismatch")] {
        std::fs::write(&sub, who).unwrap();
        let (_, hdr, _) = call(r, "GET", "/api/auth/google/start?mode=recover", "", "", &[], Value::Null).await;
        let back = format!("/api/auth/google/callback?code=x&state={}", state_of(&hdr));
        let (_, out, _) = call(r, "GET", &back, &cookie_val(&hdr), "", &[], Value::Null).await;
        assert_eq!(location(&out), want);
        let session = out.get_all(header::SET_COOKIE).iter().any(|v| v.to_str().unwrap().starts_with("cascade_session="));
        assert_eq!(session, who == "77");
    }
    let (_, _, me) = call(r, "GET", "/api/auth/me", "", "", &[], Value::Null).await;
    assert_eq!((&me["linked_providers"], &me["oauth_configured"]), (&json!(["github", "google"]), &json!({ "github": true, "google": true })));
    assert_eq!(call(r, "DELETE", "/api/auth/linked/github", c, t, &[], Value::Null).await.0, StatusCode::NO_CONTENT);
}
