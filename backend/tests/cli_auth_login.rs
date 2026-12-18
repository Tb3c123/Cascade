//! Đăng nhập codex bằng mã thiết bị và việc chặn CLI chưa đăng nhập, với một binary codex giả.
//! Một test duy nhất vì trạng thái job và bộ nhớ đệm là biến toàn cục.

#[allow(dead_code)]
mod common;

use cascade_server::cli_auth::{self, codex_login};
use cascade_server::error::AppError;
use cascade_server::orchestrator::router::RouteCandidate;
use cascade_server::state::AppState;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

fn fake_codex(dir: &Path) -> String {
    let flag = dir.join("logged-in");
    let mode = dir.join("mode");
    let script = format!(r#"#!/bin/sh
case "$1 $2" in
  "login status") if [ -f {flag} ]; then echo "Logged in using ChatGPT"; exit 0; fi; echo "Not logged in"; exit 1 ;;
  "login --device-auth")
    rm -f {flag}
    printf '1. Open\n   \033[94mhttps://auth.openai.com/codex/device\033[0m\n2. Code\n   \033[94mWXYZ-12345\033[0m\n'
    if [ "$(cat {mode} 2>/dev/null)" = hang ]; then sleep 30; fi
    sleep 1; touch {flag}; exit 0 ;;
esac
exit 2
"#, flag = flag.display(), mode = mode.display());
    let path = dir.join("codex");
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path.to_string_lossy().into_owned()
}

fn cand(cli: &str) -> RouteCandidate {
    RouteCandidate { cli: cli.into(), model: String::new(), effort: String::new(), pool: "x".into() }
}

async fn wait_for(state: &str) -> codex_login::LoginView {
    for _ in 0..50 {
        let v = codex_login::view();
        if v.state == state { return v; }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("không tới trạng thái {state}: {:?}", codex_login::view());
}

#[tokio::test]
async fn codex_device_login_and_blocking() {
    let app = common::new_test_app();
    let dir = app.root.join("bin");
    fs::create_dir_all(&dir).unwrap();
    let mut cfg = app.config.clone();
    cfg.codex_bin = fake_codex(&dir);
    let st = AppState::new(cfg, app.db.clone());
    cli_auth::invalidate().await;

    // Chưa đăng nhập: chọn tay thì báo ngay, Tự động thì bỏ qua; CLI "không rõ" vẫn được giữ.
    let manual = cli_auth::keep_logged_in(&st.config, "codex", vec![cand("codex"), cand("claude")]).await;
    assert!(matches!(manual, Err(AppError::BadRequest(ref m)) if m.contains("codex chưa đăng nhập")), "{manual:?}");
    let auto = cli_auth::keep_logged_in(&st.config, "auto", vec![cand("codex"), cand("claude")]).await.unwrap();
    assert_eq!(auto.iter().map(|c| c.cli.as_str()).collect::<Vec<_>>(), ["claude"]);
    assert!(cli_auth::keep_logged_in(&st.config, "auto", vec![cand("codex")]).await.is_err());

    // Đăng nhập: có URL và mã, xong thì trạng thái đổi sang đã đăng nhập.
    let v = codex_login::start(&st, false).await.unwrap();
    assert_eq!((v.state.as_str(), v.url.as_deref(), v.code.as_deref()), ("waiting", Some("https://auth.openai.com/codex/device"), Some("WXYZ-12345")));
    assert!(v.expires_at.is_some());
    let done = wait_for("done").await;
    assert_eq!((done.url, done.code, done.message), (None, None, None));
    let now = cli_auth::check(&st.config, false).await;
    assert!(now.iter().any(|s| s.cli == "codex" && s.logged_in == Some(true)), "{now:?}");

    // Đang đăng nhập thì phải xác nhận, vì codex xoá phiên cũ ngay khi bắt đầu.
    let no_confirm = codex_login::start(&st, false).await;
    assert!(matches!(no_confirm, Err(AppError::Conflict(ref m)) if m.contains("xác nhận")), "{no_confirm:?}");

    // Huỷ giữa chừng: dừng tiến trình, xoá URL và mã.
    fs::write(dir.join("mode"), "hang").unwrap();
    assert_eq!(codex_login::start(&st, true).await.unwrap().state, "waiting");
    codex_login::cancel();
    let c = wait_for("cancelled").await;
    assert_eq!((c.url, c.code), (None, None));

    // Đang có lượt chạy codex thì từ chối.
    let root = app.config.workspace_root.clone();
    app.db.run(move |conn| {
        cascade_server::welcome::seed(conn, &root, "xin chào")?;
        conn.execute("UPDATE messages SET status = 'streaming', cli = 'codex'", []).map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(())
    }).await.unwrap();
    let busy = codex_login::start(&st, true).await;
    assert!(matches!(busy, Err(AppError::Conflict(ref m)) if m.contains("lượt chạy codex")), "{busy:?}");
}
