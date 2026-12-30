//! Lượt từ máy khác: không gắn MCP, không kích hoạt skill cục bộ bằng `/slug`, không đưa đường dẫn ngữ cảnh.

#[allow(dead_code)]
mod common;

use cascade_server::db::thread_repo::ThreadRow;
use cascade_server::mcp::{self, Update};
use cascade_server::orchestrator::context_bridge::prepare_mcp_and_env;
use cascade_server::orchestrator::handshake::{build_turn_prompt, local_skill_hints};
use cascade_server::runner::RunSpec;
use cascade_server::workspace::slash::SlashItem;
use std::fs;

fn thread(remote: bool) -> ThreadRow {
    ThreadRow {
        id: "t_remote".into(), title: "x".into(), workspace_id: Some("Cascade".into()), workspace_path: None,
        execution_mode: "auto".into(), agent_role: "dev".into(), skills: vec!["secret-skill".into()], preferred_cli: "claude".into(),
        preferred_tier: "balanced".into(), created_at: 0, updated_at: 0, parent_thread_id: None,
        checkpoint_summary: None, preferred_model: String::new(), preferred_effort: String::new(),
        worktree_branch: None, kanboard_task_id: None, kanboard_project_id: None, is_remote_run: remote, kind: "personal".into(), archived_at: None, pinned_at: None, workflow: "chat".into(),
    }
}

#[test]
fn remote_turn_gets_no_local_skills() {
    let skill = SlashItem {
        name: "deploy".into(), kind: "skill".into(), source: "ws".into(), group: String::new(),
        description: String::new(), path: Some("/local/SKILL.md".into()),
    };
    let items = || vec![skill.clone()];
    assert!(local_skill_hints(false, "chạy /deploy", items).unwrap().contains("/local/SKILL.md"));
    assert!(local_skill_hints(true, "chạy /deploy", items).is_none());

    let app = common::new_test_app();
    let dir = app.config.data_dir.join("workspaces/Cascade");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("context.md"), "x").unwrap();
    let prompt = |remote| build_turn_prompt(&thread(remote), &app.config, "agy", &[], &[], "chào").0;
    assert!(prompt(false).contains("secret-skill") && prompt(false).contains("context.md"));
    assert!(!prompt(true).contains("secret-skill") && !prompt(true).contains("context.md"));
}

#[test]
fn remote_turn_gets_no_mcp() {
    let app = common::new_test_app();
    let c = &app.config;
    mcp::update(c, "context7", Update { enabled: Some(true), ..Default::default() }).unwrap();
    let script = app.root.join("ctx.py");
    fs::write(&script, "").unwrap();
    std::env::set_var("CASCADE_MCP_SCRIPT", &script);
    for cli in ["claude", "codex", "agy"] {
        let mut spec = RunSpec {
            thread_id: format!("t_{cli}_{}", std::process::id()), workspace_id: Some("Cascade".into()), cli: cli.into(),
            model: String::new(), effort: String::new(), execution_mode: "auto".into(), cwd: app.root.clone(),
            attach_shared_dir: true, native_session_id: None, thread_title: "x".into(), prompt: "x".into(),
            ephemeral: false, bwrap_ready: false, dispatch_depth: 0, internal_token: "tok".into(),
            run_id: "r".into(), message_id: "m".into(), strict_read_only: false,
        };
        spec.restrict(true);
        let mut cmd = tokio::process::Command::new("true");
        let mut args = vec!["prompt".to_string()];
        let _guard = prepare_mcp_and_env(c, &spec, &mut cmd, &mut args);
        assert_eq!(args, ["prompt"], "{cli}");
        let added: Vec<_> = cmd.as_std().get_envs().filter_map(|(k, v)| Some((k.to_str()?, v?.to_str()?))).collect();
        assert_eq!(added, [("CASCADE_RESTRICTED", "1")], "{cli}: ngoài cờ khóa thì chỉ được gỡ biến");
    }
}
