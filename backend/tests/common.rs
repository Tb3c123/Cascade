use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use cascade_server::api::build_router;
use cascade_server::auth::totp::totp_at_step;
use cascade_server::auth::unix_now;
use cascade_server::config::AppConfig;
use cascade_server::db::Db;
use cascade_server::state::AppState;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use tower::ServiceExt;

static SEQ: AtomicU64 = AtomicU64::new(1);

#[allow(dead_code)]
pub struct TestApp {
    pub router: Router,
    pub root: PathBuf,
    pub config: AppConfig,
    pub db: Db,
}

impl Drop for TestApp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

pub fn new_test_app() -> TestApp {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(format!("/tmp/cascade_test_{}_{}", std::process::id(), n));
    let data = root.join("data");
    let ws = root.join("Workspace");
    let shared = ws.join("shared");
    let codex_home = root.join("codex");
    let claude_home = root.join("claude");
    fs::create_dir_all(ws.join("HomeNas")).unwrap();
    fs::create_dir_all(ws.join("Cascade")).unwrap();
    fs::create_dir_all(shared.join("skills/dept-dev")).unwrap();
    fs::create_dir_all(&codex_home).unwrap();
    fs::create_dir_all(&claude_home).unwrap();

    fs::write(
        ws.join("HomeNas/project.yaml"),
        "project:\n  id: homenas\n  name: HomeNas Operations\ndepartments:\n  director:\n    swimlane: Director\n  dept-nas-ops:\n    swimlane: NAS Ops\n  dept-media:\n    swimlane: Media\n  tech-secretary:\n    display_name: Liam\n    swimlane: Tech\n",
    )
    .unwrap();
    fs::write(ws.join("HomeNas/AGENTS.md"), "# HomeNas").unwrap();
    fs::write(
        ws.join("Cascade/project.yaml"),
        "project:\n  id: cascade\n  name: Cascade\n",
    )
    .unwrap();
    fs::write(ws.join("Cascade/AGENTS.md"), "# Cascade").unwrap();
    fs::write(
        shared.join("skills/dept-dev/CATALOG.md"),
        "## Architecture\n| `rust-pro` | Rust ownership & Tokio |\n| `security-auditor` | OWASP & STRIDE |\n| `grill-me` | Interview spec |\n",
    )
    .unwrap();
    fs::write(
        codex_home.join("models_cache.json"),
        r#"{"models":[{"slug":"gpt-6.1-sol"},{"slug":"gpt-6.2-astra"}]}"#,
    )
    .unwrap();

    let cfg = AppConfig {
        port: 8098,
        db_path: data.join("cascade.db"),
        data_dir: data.clone(),
        workspace_root: ws,
        shared_dir: shared,
        claude_home,
        codex_home,
        agy_bin: "nonexistent-agy-bin".to_string(),
        claude_bin: "nonexistent-claude-bin".to_string(),
        codex_bin: "nonexistent-codex-bin".to_string(),
        cookie_secure: false,
        static_dir: std::env::var("CASCADE_STATIC_DIR").ok().map(PathBuf::from).filter(|p| p.is_dir()),
        master_key: [7u8; 32],
    };
    let db = Db::open(&cfg.db_path).unwrap();
    TestApp { router: build_router(AppState::new(cfg.clone(), db.clone())), root, config: cfg, db }
}

pub async fn send(
    app: &Router,
    req: Request<Body>,
) -> (StatusCode, axum::http::HeaderMap, Value) {
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, headers, json)
}

pub fn cookie_val(headers: &axum::http::HeaderMap) -> String {
    headers
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

pub fn decode_b32(s: &str) -> Vec<u8> {
    let alpha = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let (mut buf, mut bits, mut out) = (0u32, 0u32, Vec::new());
    for b in s.bytes() {
        if let Some(v) = alpha.iter().position(|&c| c == b) {
            buf = (buf << 5) | (v as u32);
            bits += 5;
            if bits >= 8 {
                bits -= 8;
                out.push(((buf >> bits) & 0xff) as u8);
            }
        }
    }
    out
}

#[allow(dead_code)]
pub async fn setup_active_session(app: &Router) -> (String, String, Vec<u8>) {
    let (cookie, csrf, secret, _) = setup_active_session_step(app).await; (cookie, csrf, secret)
}

/// Như trên, trả thêm bước TOTP vừa dùng để test chống dùng lại gửi đúng mã đó, không phụ thuộc giờ.
pub async fn setup_active_session_step(app: &Router) -> (String, String, Vec<u8>, u64) {
    let req = Request::post("/api/auth/setup").header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "password": "StrongPassword#2026" }).to_string())).unwrap();
    let (st, hdr, body) = send(app, req).await;
    assert_eq!(st, StatusCode::CREATED);
    let uri = body["otpauth_uri"].as_str().unwrap();
    let secret = decode_b32(uri.split("secret=").nth(1).unwrap().split('&').next().unwrap());
    let step = (unix_now() as u64) / 30;
    let code = totp_at_step(&secret, step).unwrap();
    let req2 = Request::post("/api/auth/verify-totp").header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, cookie_val(&hdr)).header("x-csrf-token", body["csrf_token"].as_str().unwrap())
        .body(Body::from(json!({ "code": code }).to_string())).unwrap();
    let (st2, hdr2, body2) = send(app, req2).await;
    assert_eq!(st2, StatusCode::OK);
    (cookie_val(&hdr2), body2["csrf_token"].as_str().unwrap().to_string(), secret, step)
}
