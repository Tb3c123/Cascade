//! Lượt remote: không bao giờ chạy agy; claude và codex không nạp MCP cá nhân.

#[allow(dead_code)]
mod common;

use cascade_server::error::AppError;
use cascade_server::orchestrator::remote_gate::{drop_agy, REMOTE_AGY_MSG};
use cascade_server::orchestrator::router::{plan_route, RouteCandidate, RouteRequest};
use cascade_server::orchestrator::settings::OrchestratorSettings;
use cascade_server::runner::{build_command, RunSpec};

fn refused<T>(res: Result<T, AppError>) -> bool {
    matches!(res, Err(AppError::Conflict(m)) if m == REMOTE_AGY_MSG)
}

fn route(cli: &str) -> Vec<RouteCandidate> {
    plan_route(&OrchestratorSettings::default(), &[], &RouteRequest {
        cli, model: None, effort: None, tier: "balanced", agent_role: "dev", auto_failover: true, now: 0, task_group: None,
    })
}

fn spec(cli: &str, remote: bool, resume: bool) -> RunSpec {
    let mut spec = RunSpec {
        thread_id: "t".into(), workspace_id: None, cli: cli.into(), model: String::new(), effort: String::new(),
        execution_mode: "auto".into(), cwd: "/tmp".into(), attach_shared_dir: true,
        native_session_id: resume.then(|| "sid".into()), thread_title: "x".into(), prompt: "hi".into(),
        ephemeral: false, bwrap_ready: true, dispatch_depth: 0, internal_token: "tok".into(),
        run_id: "r".into(), message_id: "m".into(), strict_read_only: false,
    };
    spec.restrict(remote);
    spec
}

#[test]
fn remote_routing_never_picks_agy() {
    for cli in ["auto", "claude", "codex"] {
        let kept = drop_agy(true, cli, route(cli)).unwrap();
        assert!(!kept.is_empty() && kept.iter().all(|c| c.cli != "agy"), "{cli}");
    }
    assert!(refused(drop_agy(true, "agy", route("agy"))));
    let only_agy: Vec<_> = route("auto").into_iter().filter(|c| c.cli == "agy").collect();
    assert!(!only_agy.is_empty() && refused(drop_agy(true, "auto", only_agy)));
    assert!(drop_agy(false, "agy", route("agy")).unwrap().iter().any(|c| c.cli == "agy"));
}

#[test]
fn remote_command_is_isolated() {
    let app = common::new_test_app();
    let args = |cli, remote, resume| build_command(&app.config, &spec(cli, remote, resume)).unwrap().1;
    assert!(refused(build_command(&app.config, &spec("agy", true, false))));
    for resume in [false, true] {
        let claude = args("claude", true, resume);
        assert!(claude.windows(3).any(|a| a == ["--mcp-config", r#"{"mcpServers":{}}"#, "--strict-mcp-config"]), "{claude:?}");
        let codex = args("codex", true, resume);
        assert!(codex.iter().any(|a| a == "--ignore-user-config"), "{codex:?}");
        for feature in ["apps", "plugins"] {
            assert!(codex.windows(2).any(|a| a == ["--disable", feature]), "{codex:?}");
        }
    }
    let local = [args("claude", false, false), args("codex", false, false)].concat();
    assert!(!local.iter().any(|a| a == "--strict-mcp-config" || a == "--ignore-user-config"));
}

#[tokio::test]
async fn remote_thread_asking_for_agy_gets_409() {
    use cascade_server::api::thread_create::{create_row, CreateThreadReq};
    use cascade_server::orchestrator::turn_start::{start_turn, TurnReq};
    let app = common::new_test_app();
    let st = cascade_server::state::AppState::new(app.config.clone(), app.db.clone());
    let req = CreateThreadReq { title: "x".into(), preferred_cli: Some("agy".into()), is_remote_run: true, ..Default::default() };
    let thread = create_row(&st, req).await.unwrap();
    let turn = start_turn(st, thread.id, TurnReq { content: "chào".into(), ..Default::default() }).await;
    assert!(refused(turn));
}
