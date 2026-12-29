//! Ngưỡng tự đặt có hiệu lực ở cả hai đường: gửi tin trong chat và giao việc vào chat vai trò.
#![cfg(unix)]
mod common;
mod rotate_rig;

use axum::http::StatusCode;
use cascade_server::orchestrator::settings::{load_settings, save_settings};
use rotate_rig::{rig, Rig};
use serde_json::json;

/// 120K token: dưới mức tự động 140K, nên chỉ làm mới khi ngưỡng tự đặt được áp dụng.
async fn with_setting(tokens: u64) -> Rig {
    let r = rig(120_000).await;
    r.app.db.run(move |c| {
        let mut cfg = load_settings(c)?;
        cfg.context_guard.rotate_tokens.claude = tokens;
        save_settings(c, &cfg)
    }).await.unwrap();
    r
}

#[tokio::test]
async fn chat_follows_the_setting() {
    for (setting, id) in [(0, "cl-cu"), (130_000, "cl-cu"), (110_000, "cl-moi")] {
        let r = with_setting(setting).await;
        r.say("HOI-MOI").await;
        assert_eq!(r.session().await.native_id, id, "{setting}");
    }
}

#[tokio::test]
async fn dispatch_follows_the_setting() {
    for (setting, id) in [(0, "cl-cu"), (110_000, "cl-moi")] {
        let r = with_setting(setting).await;
        let body = json!({ "cli": "claude", "role": "dev-backend", "prompt": "VIEC", "model": "opus", "workspace_id": "ws" });
        let (code, out) = r.post("/internal/delegate", body).await;
        assert_eq!(code, StatusCode::OK, "{out}");
        assert_eq!(r.session().await.native_id, id, "{setting}");
    }
}
