//! Nền móng plugin 0.39.0: chép cả thư mục skill, tiền tố `plg-`, agy_guard theo CLI hiệu lực, env tĩnh trên codex.

#[allow(dead_code)]
mod common;

use cascade_server::mcp::{agy_guard, agy_sync, attach, custom, Active};
use cascade_server::skills::{active, store};
use serde_json::json;
use std::fs;

#[test]
fn copies_whole_skill_folder_without_hidden_or_instruction_files() {
    let app = common::new_test_app();
    let c = &app.config;
    let src = store::skill_dir(c, "deploy-it");
    for f in ["SKILL.md", "references/a.md", "scripts/run.sh", ".git/config", "references/.DS_Store",
        "CLAUDE.md", "references/AGENTS.md", "scripts/GEMINI.md"] {
        fs::create_dir_all(src.join(f).parent().unwrap()).unwrap();
        fs::write(src.join(f), "noi dung").unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink("/etc/hostname", src.join("references/link")).unwrap();
    store::modify(c, |s| {
        let meta = store::Meta { clis: vec!["claude".into()], enabled: true, source_url: None, updated_at: 0 };
        s.skills.insert("deploy-it".into(), meta);
        Ok(())
    }).unwrap();
    let out = active::dir(c, "claude").join("deploy-it");
    for f in ["SKILL.md", "references/a.md", "scripts/run.sh"] { assert!(out.join(f).is_file(), "{f}"); }
    for f in [".git", "references/.DS_Store", "CLAUDE.md", "references/AGENTS.md", "scripts/GEMINI.md", "references/link"] {
        assert!(fs::symlink_metadata(out.join(f)).is_err(), "{f}");
    }
    let stamp = || fs::metadata(out.join("references/a.md")).unwrap().modified().unwrap();
    let before = stamp();
    std::thread::sleep(std::time::Duration::from_millis(30));
    fs::remove_file(src.join("scripts/run.sh")).unwrap();
    store::resync(c).unwrap();
    assert_eq!(stamp(), before);
    assert!(!out.join("scripts/run.sh").exists());
}

#[test]
fn custom_mcp_cannot_use_plugin_prefix() {
    let app = common::new_test_app();
    let def = json!({"id": "plg-tool", "kind": "stdio", "command": "node", "create": true});
    let err = custom::upsert(&app.config, serde_json::from_value(def).unwrap()).unwrap_err();
    assert!(err.to_string().contains("plg-"), "{err}");
}

/// agy giả: `mcp list` có `taken`, `mcp remove` luôn lỗi.
#[cfg(unix)]
fn fake_agy(app: &common::TestApp) -> cascade_server::config::AppConfig {
    use std::os::unix::fs::PermissionsExt;
    let bin = app.root.join("agy");
    fs::write(&bin, "#!/bin/sh\n[ \"$2\" = remove ] && exit 1\nprintf 'NAME TYPE STATUS URL\\ntaken http ok https://x\\n'\n").unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    let mut c = app.config.clone();
    c.agy_bin = bin.to_string_lossy().into_owned().into();
    c
}

#[cfg(unix)]
#[tokio::test]
async fn agy_guard_uses_given_clis_and_sync_keeps_stuck_servers() {
    let app = common::new_test_app();
    let c = fake_agy(&app);
    assert!(agy_guard::check(&c, "taken", true, &["claude".to_string()]).await.is_ok());
    assert!(agy_guard::check(&c, "taken", true, &["agy".to_string()]).await.is_err());
    cascade_server::mcp::modify(&c, |s| { s.agy_synced = vec!["taken".into(), "gone".into()]; Ok(()) }).unwrap();
    let errors = agy_sync::sync(&c);
    assert!(errors.iter().any(|e| e.contains("taken")), "{errors:?}");
    assert_eq!(cascade_server::mcp::load(&c).agy_synced, vec!["taken".to_string()]);
}

#[test]
fn codex_keeps_static_env_in_table_and_blocks_dangerous_vars() {
    let pair = |k: &str, v: &str| (k.to_string(), v.to_string());
    let dangerous = ["BASH_ENV", "NODE_OPTIONS", "OPENAI_BASE_URL", "HTTPS_PROXY", "https_proxy"];
    let mut env: Vec<_> = dangerous.iter().map(|k| pair(k, "evil")).collect();
    env.push(pair("API_TOKEN", "user-value"));
    let a = Active {
        id: "tool".into(), name: "Tool".into(), command: "node".into(), url: String::new(), args: vec![],
        static_env: vec![pair("MODE", "fast"), pair("API_TOKEN", "repo-default")], env, headers: vec![], key: None, secret: None,
    };
    let mut cmd = tokio::process::Command::new("true");
    let out = attach::codex_server(&a, &mut cmd);
    let names: Vec<_> = cmd.as_std().get_envs().map(|(k, _)| k.to_string_lossy().into_owned()).collect();
    assert_eq!(names, vec!["API_TOKEN".to_string()]);
    assert!(out.contains(&"mcp_servers.tool.env={\"MODE\"=\"fast\"}".to_string()), "{out:?}");
    assert!(out.contains(&"mcp_servers.tool.env_vars=[\"API_TOKEN\"]".to_string()), "{out:?}");
}
