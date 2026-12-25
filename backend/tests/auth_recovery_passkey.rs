//! Cờ RESET_AUTH, mã khôi phục dùng một lần, và Passkey với cặp khóa P-256 thật.
mod common;

use axum::body::Body;
use axum::http::{header, HeaderMap, Request, StatusCode};
use axum::Router;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use cascade_server::auth::recovery::apply_reset_flag;
use cascade_server::error::AppError;
use common::{cookie_val, new_test_app, send, setup_active_session};
use p256::ecdsa::{signature::Signer, Signature, SigningKey};
use p256::pkcs8::EncodePublicKey;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const HOST: &str = "cascade.test:8098";
const NEW_PW: &str = "Moi#2026";

async fn call(app: &Router, method: &str, path: &str, auth: Option<(&str, &str)>, body: Value) -> (StatusCode, HeaderMap, Value) {
    let mut req = Request::builder().method(method).uri(path).header(header::HOST, HOST)
        .header(header::ORIGIN, format!("https://{HOST}")).header(header::CONTENT_TYPE, "application/json");
    if let Some((cookie, csrf)) = auth {
        req = req.header(header::COOKIE, cookie).header("x-csrf-token", csrf);
    }
    send(app, req.body(Body::from(body.to_string())).unwrap()).await
}

async fn assert_active(app: &Router, headers: &HeaderMap) {
    let (_, _, me) = call(app, "GET", "/api/auth/me", Some((&cookie_val(headers), "")), Value::Null).await;
    assert_eq!(me["stage"], "active");
}

fn client_data(kind: &str, challenge: &Value, origin: &str) -> String {
    json!({ "type": kind, "challenge": challenge, "origin": origin, "crossOrigin": false }).to_string()
}

/// Ký giống thiết bị thật: authenticatorData || SHA-256(clientDataJSON), chữ ký DER.
fn assertion(key: &SigningKey, client: &str, rp: &str, flags: u8, count: u32) -> Value {
    let mut auth = Sha256::digest(rp.as_bytes()).to_vec();
    auth.push(flags);
    auth.extend_from_slice(&count.to_be_bytes());
    let msg = [auth.as_slice(), &Sha256::digest(client.as_bytes())[..]].concat();
    let sig: Signature = key.sign(&msg);
    json!({ "cred_id": B64.encode(b"cred-1"), "authenticator_data_b64": B64.encode(&auth),
        "client_data_json_b64": B64.encode(client), "signature_b64": B64.encode(sig.to_der().as_bytes()) })
}

#[tokio::test]
async fn reset_flag_clears_auth_but_keeps_chats() {
    let app = new_test_app();
    setup_active_session(&app.router).await;
    app.db.run(|c| c.execute_batch(
        "INSERT INTO threads (id, title, created_at, updated_at) VALUES ('t1', 'Giữ lại', 1, 1);
         INSERT INTO messages (id, thread_id, seq, run_id, role, content, status, created_at)
           VALUES ('m1', 't1', 1, 'r1', 'user', 'xin chào', 'complete', 1);
         INSERT INTO auth_passkeys (cred_id, label, public_key_spki, created_at) VALUES ('c', 'l', x'00', 1);
         INSERT INTO auth_recovery_codes (id, code_hash, created_at) VALUES ('i', 'h', 1);")
        .map_err(|e| AppError::Internal(e.to_string()))).await.unwrap();
    assert!(!apply_reset_flag(&app.config.data_dir, &app.db).await, "không có cờ thì không được xóa");
    for name in ["RESET_AUTH", "RESET_AUTH.txt"] {
        let flag = app.config.data_dir.join(name);
        std::fs::write(&flag, "").unwrap();
        assert!(apply_reset_flag(&app.config.data_dir, &app.db).await);
        assert!(!flag.exists());
    }
    let count = |table: &'static str| app.db.run(move |c| c
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get::<_, i64>(0))
        .map_err(|e| AppError::Internal(e.to_string())));
    for table in ["auth_config", "sessions", "auth_passkeys", "auth_recovery_codes"] {
        assert_eq!(count(table).await.unwrap(), 0, "{table}");
    }
    assert_eq!((count("threads").await.unwrap(), count("messages").await.unwrap()), (1, 1));
    let (_, _, me) = call(&app.router, "GET", "/api/auth/me", None, Value::Null).await;
    assert_eq!(me["setup_required"], true);
}

#[tokio::test]
async fn recovery_code_resets_password_once() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let path = "/api/auth/recovery/reset";
    assert_eq!(call(&app.router, "POST", "/api/auth/recovery/regenerate", None, Value::Null).await.0, StatusCode::UNAUTHORIZED);
    let (st, _, body) = call(&app.router, "POST", "/api/auth/recovery/regenerate", Some((&cookie, &csrf)), Value::Null).await;
    assert_eq!(st, StatusCode::OK);
    let codes = body["codes"].as_array().unwrap();
    assert_eq!(codes.len(), 8);

    let short = call(&app.router, "POST", path, None, json!({ "code": codes[0], "new_password": "ngan" })).await;
    assert_eq!(short.0, StatusCode::BAD_REQUEST);
    let (st, hdr, body) = call(&app.router, "POST", path, None, json!({ "code": codes[0], "new_password": NEW_PW })).await;
    assert_eq!((st, &body["stage"]), (StatusCode::OK, &json!("active")));
    assert!(body["csrf_token"].is_string());
    assert_active(&app.router, &hdr).await;
    let (_, _, me) = call(&app.router, "GET", "/api/auth/me", Some((&cookie, "")), Value::Null).await;
    assert!(me["stage"].is_null(), "phiên cũ phải bị thu hồi");
    assert_eq!(me["recovery_codes_left"], 7);

    let (st, hdr, _) = call(&app.router, "POST", path, None, json!({ "code": codes[0], "new_password": NEW_PW })).await;
    assert_eq!((st, hdr.contains_key(header::SET_COOKIE)), (StatusCode::UNAUTHORIZED, false));
    // TOTP đã tắt nên mật khẩu mới vào thẳng; mật khẩu cũ không còn dùng được.
    let (_, hdr, body) = call(&app.router, "POST", "/api/auth/login", None, json!({ "password": NEW_PW })).await;
    assert_eq!(body["stage"], "active");
    assert_active(&app.router, &hdr).await;
    let old = call(&app.router, "POST", "/api/auth/login", None, json!({ "password": "StrongPassword#2026" })).await;
    assert_eq!(old.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn passkey_register_and_login_with_real_key() {
    let app = new_test_app();
    let r = &app.router;
    let (cookie, csrf, _) = setup_active_session(r).await;
    let auth = Some((cookie.as_str(), csrf.as_str()));
    let key = SigningKey::from_slice(&[42u8; 32]).unwrap();
    let origin = format!("https://{HOST}");

    let (st, _, start) = call(r, "POST", "/api/auth/passkeys/register/start", auth, Value::Null).await;
    assert_eq!((st, &start["rp_id"], &start["rp_name"]), (StatusCode::OK, &json!("cascade.test"), &json!("Cascade")));
    let spki = key.verifying_key().to_public_key_der().unwrap();
    let mut reg = json!({ "label": "iPhone", "cred_id": B64.encode(b"cred-1"), "public_key_spki_b64": B64.encode(spki.as_bytes()),
        "client_data_json_b64": B64.encode(client_data("webauthn.get", &start["challenge"], &origin)) });
    let finish = "/api/auth/passkeys/register/finish";
    assert_eq!(call(r, "POST", finish, auth, reg.clone()).await.0, StatusCode::BAD_REQUEST, "sai type");
    reg["client_data_json_b64"] = json!(B64.encode(client_data("webauthn.create", &start["challenge"], &origin)));
    let (st, _, body) = call(r, "POST", finish, auth, reg.clone()).await;
    assert_eq!((st, &body["item"]["label"]), (StatusCode::OK, &json!("iPhone")));
    assert_eq!(call(r, "POST", finish, auth, reg).await.0, StatusCode::BAD_REQUEST, "challenge chỉ dùng một lần");

    let login = |evil_origin: bool, rp: &'static str, flags: u8, count: u32, tamper: bool| {
        let (key, origin) = (key.clone(), if evil_origin { "https://evil.test".to_string() } else { origin.clone() });
        async move {
            let (_, _, s) = call(r, "POST", "/api/auth/passkeys/login/start", None, Value::Null).await;
            assert_eq!(s["allow_credentials"], json!([B64.encode(b"cred-1")]));
            let signer = if tamper { SigningKey::from_slice(&[43u8; 32]).unwrap() } else { key };
            let req = assertion(&signer, &client_data("webauthn.get", &s["challenge"], &origin), rp, flags, count);
            let (st, hdr, _) = call(r, "POST", "/api/auth/passkeys/login/finish", None, req.clone()).await;
            (st, hdr, req)
        }
    };
    let (st, hdr, req) = login(false, "cascade.test", 0x05, 1, false).await;
    assert_eq!(st, StatusCode::OK);
    assert_active(r, &hdr).await;
    assert_eq!(call(r, "POST", "/api/auth/passkeys/login/finish", None, req).await.0, StatusCode::UNAUTHORIZED, "phát lại");
    let (st, hdr, _) = login(false, "cascade.test", 0x05, 2, true).await;
    assert_eq!((st, hdr.contains_key(header::SET_COOKIE)), (StatusCode::UNAUTHORIZED, false), "chữ ký của khóa khác");
    assert_eq!(login(false, "cascade.test", 0x04, 2, false).await.0, StatusCode::UNAUTHORIZED, "thiếu cờ UP");
    assert_eq!(login(false, "cascade.test", 0x05, 1, false).await.0, StatusCode::UNAUTHORIZED, "bộ đếm lùi");
    assert_eq!(login(true, "cascade.test", 0x05, 2, false).await.0, StatusCode::TOO_MANY_REQUESTS, "lần sai thứ 5 thì khóa");
    assert_eq!(login(false, "cascade.test", 0x05, 2, false).await.0, StatusCode::TOO_MANY_REQUESTS);
}
