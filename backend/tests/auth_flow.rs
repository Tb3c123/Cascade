mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::{cookie_val, new_test_app, send, setup_active_session_step};
use cascade_server::auth::totp::{totp_at_step, verify_totp_code};
use serde_json::json;

#[tokio::test]
async fn full_auth_setup_totp_replay_csrf_lockout_and_logout_all() {
    let app = new_test_app();
    let (st, _, me) = send(&app.router, Request::get("/api/auth/me").body(Body::empty()).unwrap()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me["setup_required"], true);
    assert!(me["csrf_token"].is_null());

    let (cookie, csrf, secret, used_step) = setup_active_session_step(&app.router).await;
    let (_, _, recovered) = send(&app.router, Request::get("/api/auth/me")
        .header(header::COOKIE, &cookie).body(Body::empty()).unwrap()).await;
    assert_eq!(recovered["stage"], "active");
    assert_eq!(recovered["csrf_token"], csrf);
    let csrf = recovered["csrf_token"].as_str().filter(|s| !s.is_empty()).unwrap();

    // Duplicate setup must return 409 Conflict
    let dup = Request::post("/api/auth/setup")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "password": "AnotherPassword#123" }).to_string()))
        .unwrap();
    assert_eq!(send(&app.router, dup).await.0, StatusCode::CONFLICT);

    // Missing X-CSRF-Token on mutating request returns 403
    let no_csrf = Request::post("/api/threads")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .body(Body::from(json!({ "title": "Fail" }).to_string()))
        .unwrap();
    assert_eq!(send(&app.router, no_csrf).await.0, StatusCode::FORBIDDEN);

    // Mismatched Origin returns 403
    let bad_origin = Request::post("/api/threads")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::HOST, "localhost:8098")
        .header(header::ORIGIN, "https://evil.example")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", csrf)
        .body(Body::from(json!({ "title": "Fail" }).to_string()))
        .unwrap();
    assert_eq!(send(&app.router, bad_origin).await.0, StatusCode::FORBIDDEN);

    // Replaying the same TOTP step after login must be rejected
    let login_req = Request::post("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "password": "StrongPassword#2026" }).to_string()))
        .unwrap();
    let (lst, lhdr, lbody) = send(&app.router, login_req).await;
    assert_eq!(lst, StatusCode::OK);
    let (_, _, challenge) = send(&app.router, Request::get("/api/auth/me")
        .header(header::COOKIE, cookie_val(&lhdr)).body(Body::empty()).unwrap()).await;
    assert_eq!(challenge["stage"], "totp");
    assert_eq!(challenge["csrf_token"], lbody["csrf_token"]);
    assert!(!challenge["csrf_token"].as_str().unwrap().is_empty());
    // Gửi lại đúng mã của bước đã dùng lúc setup; tính theo giờ hiện tại sẽ hỏng khi vừa sang bước 30 giây mới.
    let same_code = totp_at_step(&secret, used_step).unwrap();
    let replay_req = Request::post("/api/auth/verify-totp")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, cookie_val(&lhdr))
        .header("x-csrf-token", challenge["csrf_token"].as_str().unwrap())
        .body(Body::from(json!({ "code": same_code }).to_string()))
        .unwrap();
    assert_eq!(send(&app.router, replay_req).await.0, StatusCode::UNAUTHORIZED);

    // Logout-all revokes existing active session
    let lout = Request::post("/api/auth/logout-all")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", csrf)
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app.router, lout).await.0, StatusCode::NO_CONTENT);
    let denied = Request::get("/api/workspaces")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app.router, denied).await.0, StatusCode::UNAUTHORIZED);

    // 5 failed password attempts trigger 429 with Retry-After
    for i in 0..5 {
        let req = Request::post("/api/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({ "password": "WrongPassword!" }).to_string()))
            .unwrap();
        let (code, hdrs, _) = send(&app.router, req).await;
        if i < 4 {
            assert_eq!(code, StatusCode::UNAUTHORIZED);
        } else {
            assert_eq!(code, StatusCode::TOO_MANY_REQUESTS);
            assert!(hdrs.contains_key(header::RETRY_AFTER));
        }
    }
}

#[test]
fn totp_replay_rejected_across_step_boundary() {
    let (secret, s) = (b"12345678901234567890", 1_000_000_u64);
    let code = totp_at_step(secret, s).unwrap();
    assert_eq!(verify_totp_code(secret, &code, s * 30, None).unwrap(), Some(s as i64));
    for now in [s * 30 + 29, (s + 1) * 30, (s + 1) * 30 + 29] {
        assert_eq!(verify_totp_code(secret, &code, now, Some(s as i64)).unwrap(), None, "now={now}");
    }
}

#[tokio::test]
async fn setup_csrf_survives_reload() {
    let app = new_test_app();
    let (status, headers, setup) = send(&app.router, Request::post("/api/auth/setup")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({"password": "StrongPassword#2026"}).to_string())).unwrap()).await;
    assert_eq!(status, StatusCode::CREATED);
    let (_, _, me) = send(&app.router, Request::get("/api/auth/me")
        .header(header::COOKIE, cookie_val(&headers)).body(Body::empty()).unwrap()).await;
    assert_eq!(me["stage"], "totp");
    assert_eq!(me["csrf_token"], setup["csrf_token"]);
    let csrf = me["csrf_token"].as_str().filter(|s| !s.is_empty()).unwrap();
    let (status, _, _) = send(&app.router, Request::post("/api/auth/verify-totp")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, cookie_val(&headers)).header("x-csrf-token", csrf)
        .body(Body::from(json!({"code": "invalid"}).to_string())).unwrap()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[test]
fn attachment_links_are_scoped_to_thread() {
    use cascade_server::db::settings_repo::{format_attachment_prompt, link_attachments};
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE attachments (
        id TEXT, thread_id TEXT, message_seq INTEGER, storage_key TEXT,
        filename TEXT, media_type TEXT, size_bytes INTEGER, created_at INTEGER);
        INSERT INTO attachments VALUES ('a', 't', NULL, 'key', 'note.txt', 'text/plain', 1, 0);
        INSERT INTO attachments VALUES ('b', 'other', NULL, 'secret', 'secret.txt', 'text/plain', 1, 0);")
        .unwrap();
    let rows = link_attachments(&conn, "t", 7, &["a".into(), "b".into(), "missing".into()]).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].message_seq, Some(7));
    assert_eq!(format_attachment_prompt(std::path::Path::new("/tmp/atts"), &rows),
        "\n\n[Tệp đính kèm]\n- note.txt (text/plain): /tmp/atts/key");
    assert_eq!(format_attachment_prompt(std::path::Path::new("/tmp"), &[]), "");
    let seq: Option<i64> = conn.query_row("SELECT message_seq FROM attachments WHERE id = 'b'",
        [], |r| r.get(0)).unwrap();
    assert_eq!(seq, None);
}
