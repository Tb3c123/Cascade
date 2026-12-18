//! API key: claude giữ mã hóa và chỉ lộ 4 ký tự cuối; codex nhận key qua stdin của binary giả, không lưu ở Cascade.

#[allow(dead_code)]
mod common;

use cascade_server::cli_auth::{self, api_key};
use cascade_server::error::AppError;
use cascade_server::state::AppState;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn fake_codex(dir: &Path) -> String {
    let saved = dir.join("key");
    let script = format!(r#"#!/bin/sh
case "$1 $2" in
  "login status") if [ -f {saved} ]; then echo "Logged in using an API key"; exit 0; fi; echo "Not logged in"; exit 1 ;;
  "login --with-api-key") read k; case "$k" in *bad*) echo "Error: invalid key $k" >&2; exit 1 ;; esac; echo "$k" > {saved}; exit 0 ;;
esac
exit 2
"#, saved = saved.display());
    let path = dir.join("codex");
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path.to_string_lossy().into_owned()
}

const CLAUDE_KEY: &str = "sk-ant-api03-testtesttesttest-WXYZ";

#[tokio::test]
async fn claude_and_codex_api_keys() {
    let app = common::new_test_app();
    let dir = app.root.join("bin");
    fs::create_dir_all(&dir).unwrap();
    let mut cfg = app.config.clone();
    cfg.codex_bin = fake_codex(&dir);
    let st = AppState::new(cfg, app.db.clone());
    let c = &st.config;

    assert_eq!(api_key::view_keys(c)["claude"]["set"], false);
    assert!(matches!(api_key::set_claude(c, "abc").await, Err(AppError::BadRequest(_))));
    api_key::set_claude(c, &format!("  {CLAUDE_KEY}\n")).await.unwrap();
    let v = api_key::view_keys(c);
    assert_eq!((v["claude"]["set"].clone(), v["claude"]["hint"].clone()), (true.into(), "…WXYZ".into()));
    assert!(!v.to_string().contains("testtest"), "không trả key");
    let file = c.data_dir.join("cli-keys.json");
    assert!(!fs::read_to_string(&file).unwrap().contains("testtest"), "key trong tệp đã mã hóa");
    assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(api_key::claude_key(c).as_deref(), Some(CLAUDE_KEY));
    api_key::clear_claude(c).await.unwrap();
    assert_eq!(api_key::claude_key(c), None);

    cli_auth::invalidate().await;
    assert!(matches!(api_key::set_codex(&st, "nope", false).await, Err(AppError::BadRequest(_))));
    let err = api_key::set_codex(&st, "sk-proj-bad-0123456789abcdef", false).await.unwrap_err();
    let msg = format!("{err:?}");
    assert!(msg.contains("không nhận") && !msg.contains("0123456789abcdef"), "lỗi che key: {msg}");
    api_key::set_codex(&st, "sk-proj-good-0123456789abcdef", false).await.unwrap();
    assert_eq!(fs::read_to_string(dir.join("key")).unwrap().trim(), "sk-proj-good-0123456789abcdef");
    let again = api_key::set_codex(&st, "sk-proj-good-0123456789abcdef", false).await;
    assert!(matches!(again, Err(AppError::Conflict(_))), "đang đăng nhập thì cần xác nhận");
    api_key::set_codex(&st, "sk-proj-new-0123456789abcdef", true).await.unwrap();
    assert!(!c.data_dir.join("cli-keys.json").exists() || !fs::read_to_string(c.data_dir.join("cli-keys.json")).unwrap().contains("sk-proj"));
}
