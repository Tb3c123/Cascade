//! Danh mục MCP: bật cần khóa bắt buộc, khóa mã hóa, gắn cho claude/codex không lộ khóa, đồng bộ agy, nút Kiểm tra.

#[allow(dead_code)]
mod common;

use cascade_server::error::AppError;
use cascade_server::mcp::{self, agy_sync, attach, probe, Update};
use std::fs;
use std::os::unix::fs::PermissionsExt;

const PAT: &str = "github_pat_TESTSECRET1234";

fn upd(enabled: Option<bool>, secret: Option<&str>) -> Update {
    Update { enabled, secret: secret.map(String::from), ..Default::default() }
}

/// Server MCP giả viết bằng sh, đặt tên `python3` trên PATH (image test không có python).
const FAKE_MCP: &str = r#"#!/bin/sh
while read -r line; do
  case "$line" in
    *'"id":1'*) echo '{"jsonrpc":"2.0","id":1,"result":{"capabilities":{}}}' ;;
    *'"id":2'*) echo '{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"list_tables"},{"name":"read_query"}]}}' ;;
  esac
done
"#;

#[tokio::test]
async fn mcp_catalog_flow() {
    let app = common::new_test_app();
    let mut cfg = app.config.clone();
    let log = app.root.join("agy.log");
    let agy = app.root.join("agy");
    fs::write(&agy, format!("#!/bin/sh\necho \"$*\" >> {}\n", log.display())).unwrap();
    fs::set_permissions(&agy, fs::Permissions::from_mode(0o755)).unwrap();
    cfg.agy_bin = agy.to_string_lossy().into_owned();
    let c = &cfg;

    assert!(matches!(mcp::update(c, "github", upd(Some(true), None)), Err(AppError::BadRequest(_))), "GitHub cần khóa");
    assert!(matches!(mcp::update(c, "sqlite-ro", upd(Some(true), None)), Err(AppError::BadRequest(_))), "thiếu tool trong kit");
    assert!(matches!(mcp::update(c, "nope", upd(Some(true), None)), Err(AppError::NotFound(_))));
    mcp::update(c, "github", upd(Some(true), Some(PAT))).unwrap();
    mcp::update(c, "context7", Update { enabled: Some(true), clis: Some(vec!["claude".into()]), ..Default::default() }).unwrap();
    let raw = fs::read_to_string(c.data_dir.join("mcp.json")).unwrap();
    assert!(!raw.contains("TESTSECRET"), "khóa đã mã hóa");
    let view = mcp::routes::view(c);
    let gh = view["items"].as_array().unwrap().iter().find(|i| i["id"] == "github").unwrap().clone();
    assert_eq!((gh["enabled"].clone(), gh["hint"].clone()), (true.into(), "…1234".into()));
    assert!(!view.to_string().contains("TESTSECRET"));

    let claude = attach::claude_servers(c);
    assert_eq!(claude["github"]["headers"]["Authorization"], format!("Bearer {PAT}"));
    assert_eq!(claude["context7"]["command"], "npx");
    let mut cmd = tokio::process::Command::new("true");
    let codex = attach::codex_overrides(c, &mut cmd);
    assert!(codex.iter().any(|o| o == "mcp_servers.github.bearer_token_env_var=\"CASCADE_MCP_GITHUB\""), "{codex:?}");
    assert!(!codex.iter().any(|o| o.contains("context7")), "context7 chỉ bật cho claude");
    assert!(!codex.join(" ").contains("TESTSECRET"), "khóa không nằm trong dòng lệnh");
    let envs: Vec<_> = cmd.as_std().get_envs().map(|(k, v)| (k.to_owned(), v.map(|v| v.to_owned()))).collect();
    assert!(envs.iter().any(|(k, v)| k == "CASCADE_MCP_GITHUB" && v.as_deref() == Some(std::ffi::OsStr::new(PAT))));

    assert!(agy_sync::sync(c).is_empty());
    assert!(agy_sync::sync(c).is_empty());
    let calls = fs::read_to_string(&log).unwrap();
    let lines: Vec<&str> = calls.lines().collect();
    assert_eq!(lines, [
        format!("mcp add -H Authorization: Bearer {PAT} github https://api.githubcopilot.com/mcp/").as_str(),
        "mcp remove github",
        format!("mcp add -H Authorization: Bearer {PAT} github https://api.githubcopilot.com/mcp/").as_str(),
    ], "chỉ gỡ phần Cascade đã thêm");
    mcp::update(c, "github", Update { enabled: Some(false), clear_secret: true, ..Default::default() }).unwrap();
    assert!(mcp::active(c, "claude").iter().all(|a| a.preset.id != "github"));

    let tool = c.shared_dir.join("tools/mcp_servers");
    fs::create_dir_all(&tool).unwrap();
    fs::write(tool.join("sqlite_ro_mcp.py"), "").unwrap();
    let bin = app.root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("python3"), FAKE_MCP).unwrap();
    fs::set_permissions(bin.join("python3"), fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()));
    let r = probe::test(c, "sqlite-ro").await.unwrap();
    assert!(r.ok, "{:?}", r.error);
    assert_eq!(r.tools, ["list_tables", "read_query"]);
    let r = probe::test(c, "github").await.unwrap();
    assert_eq!(r.error.as_deref(), Some("Cần nhập khóa trước."));
    mcp::update(c, "sqlite-ro", upd(Some(true), None)).unwrap();
    assert!(mcp::active(c, "codex").iter().any(|a| a.preset.id == "sqlite-ro"));
}
