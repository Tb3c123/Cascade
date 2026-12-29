//! codex chỉ nhận cờ sandbox trước `resume`.

use cascade_server::config::AppConfig;
use cascade_server::runner::{codex, RunSpec};

#[test]
fn sandbox_flags_stay_before_resume() {
    let cfg = AppConfig {
        port: 0, db_path: "/tmp/x.db".into(), data_dir: "/tmp".into(), workspace_root: "/tmp".into(),
        shared_dir: "/tmp".into(), claude_home: "/tmp".into(), codex_home: "/tmp".into(), agy_bin: "a".into(),
        claude_bin: "c".into(), codex_bin: "x".into(), cookie_secure: false, static_dir: None, master_key: [0; 32],
    };
    let mut spec = RunSpec {
        thread_id: "t".into(), workspace_id: None, cli: "codex".into(), model: "m".into(), effort: "low".into(),
        execution_mode: "plan".into(), cwd: "/tmp".into(), attach_shared_dir: true, native_session_id: Some("sid".into()),
        thread_title: "T".into(), prompt: "hi".into(), ephemeral: false, bwrap_ready: true, dispatch_depth: 0,
        internal_token: String::new(), run_id: String::new(), message_id: String::new(), strict_read_only: false,
    };
    for mode in ["plan", "edit", "auto", "turbo"] {
        spec.execution_mode = mode.into();
        let args = codex::build_args(&cfg, &spec).unwrap();
        let resume = args.iter().position(|a| a == "resume").expect("resume");
        assert!(args.iter().skip(resume).all(|a| !["--sandbox", "--approve-for-me", "--add-dir"].contains(&a.as_str())), "{args:?}");
        assert_eq!(&args[args.len() - 2..], ["sid", "hi"]);
    }
    // Khóa quyền: đổi các cờ này là làm phiên codex bị chặn trở lại.
    for (mode, sandbox) in [("plan", "read-only"), ("edit", "workspace-write"), ("auto", "danger-full-access")] {
        spec.execution_mode = mode.into();
        let args = codex::build_args(&cfg, &spec).unwrap();
        assert!(args.windows(2).any(|a| a[0] == "--sandbox" && a[1] == sandbox), "{mode}: {args:?}");
    }
    for mode in ["plan", "edit", "auto", "turbo"] {
        spec.execution_mode = mode.into();
        let args = codex::build_args(&cfg, &spec).unwrap();
        assert!(!args.iter().any(|a| a == "--approve-for-me"), "codex không nhận cờ này cùng --sandbox");
    }
    spec.execution_mode = "edit".into();
    let root = std::env::temp_dir().join("cascade_codex_git");
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join("sub")).unwrap();
    spec.cwd = root.join("sub");
    let args = codex::build_args(&cfg, &spec).unwrap().join(" ");
    assert!(args.contains("network_access=true") && args.contains("cascade_codex_git/.git\""), "git cần mạng và .git: {args}");
    spec.bwrap_ready = false;
    spec.execution_mode = "auto".into();
    assert!(codex::build_args(&cfg, &spec).is_ok(), "auto không cần bwrap");
    spec.native_session_id = None;
    assert!(!codex::build_args(&cfg, &spec).unwrap().iter().any(|a| a == "resume"));
}
