//! Bảng ngữ cảnh: đo token agy, mức nhắc và khả năng nén theo CLI, cài đặt Wrap-up cũ vẫn đọc được.
mod common;

use cascade_server::db::cli_session_repo as repo;
use cascade_server::orchestrator::settings::{load_settings, OrchestratorSettings};
use cascade_server::runner::RunSpec;
use cascade_server::session::context_size::{measure, measure_agy, with_levels, ContextGuardConfig};
use cascade_server::storage::preview::transcript_path;
use common::new_test_app;
use serde_json::{json, Value};
use std::{fs, path::PathBuf};

fn spec(cli: &str, ephemeral: bool) -> RunSpec {
    RunSpec {
        thread_id: "t".into(), workspace_id: None, cli: cli.into(), model: String::new(), effort: String::new(),
        execution_mode: "auto".into(), cwd: PathBuf::from("/tmp"), attach_shared_dir: false, native_session_id: None,
        thread_title: "T".into(), prompt: String::new(), ephemeral, bwrap_ready: false, dispatch_depth: 0,
        internal_token: String::new(), run_id: "r".into(), message_id: "m".into(), strict_read_only: false,
    }
}

#[tokio::test]
async fn agy_context_is_the_last_planner_response() {
    let app = new_test_app();
    let write = |id: &str, body: &str| {
        let path = transcript_path(&app.config, id);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    };
    let step = |kind: &str, new: i64, cached: i64| json!({"type": kind, "input_tokens": new, "cache_read_tokens": cached, "output_tokens": 9}).to_string();
    write("ok", &[step("PLANNER_RESPONSE", 10, 20), step("PLANNER_RESPONSE", 3993, 59_290),
        json!({"type": "PLANNER_RESPONSE"}).to_string(), step("OTHER", 1, 1), "{hỏng".into()].join("\n"));
    write("rỗng", "không phải json\n");
    let (agy, cfg) = (spec("agy", false), &app.config);
    assert_eq!(measure_agy(cfg, &agy, Some("ok")).await, Some(63_283));
    assert_eq!(measure(cfg, &agy, Some("ok")).await, Some(63_283));
    assert_eq!(measure_agy(cfg, &agy, Some("rỗng")).await, None);
    assert_eq!(measure_agy(cfg, &agy, Some("không có")).await, None);
    assert_eq!(measure_agy(cfg, &agy, None).await, None);
    assert_eq!(measure_agy(cfg, &spec("agy", true), Some("ok")).await, None);
    assert_eq!(measure_agy(cfg, &spec("claude", false), Some("ok")).await, None);
}

#[tokio::test]
async fn levels_say_which_cli_can_compact() {
    let app = new_test_app();
    let rows = app.db.run(|c| {
        c.execute("INSERT INTO threads (id,title,created_at,updated_at) VALUES ('t','T',0,0)", []).unwrap();
        for cli in ["agy", "claude", "codex"] { repo::attach_cli_session(c, "t", cli, cli, true, 1)?; }
        c.execute("UPDATE thread_cli_sessions SET ctx_tokens = 400000", []).unwrap();
        repo::list_cli_sessions(c, "t")
    }).await.unwrap();
    let got = with_levels(rows, &ContextGuardConfig::default());
    assert_eq!(got.iter().map(|r| r["compact_supported"].as_bool().unwrap()).collect::<Vec<_>>(), [false, true, false]);
    assert_eq!(got[0]["compact_reason"], "agy chưa có cờ nén ngữ cảnh headless");
    assert_eq!(got[1]["compact_reason"], Value::Null);
    assert!(got[2]["compact_reason"].as_str().unwrap().contains("/compact"));
    // 400K: dưới 70% cửa sổ 1M của agy, vượt 70% cửa sổ 200K của codex.
    assert_eq!([&got[0]["over_tokens"], &got[2]["over_tokens"]], [false, true]);
}

#[tokio::test]
async fn auto_wrap_up_is_off_unless_the_user_saved_it() {
    let app = new_test_app();
    app.db.run(|c| {
        assert!(!load_settings(c)?.auto_wrap_up);
        let mut raw = serde_json::to_value(OrchestratorSettings::default()).unwrap();
        for (saved, want) in [(json!(true), true), (json!(false), false), (Value::Null, false)] {
            raw["auto_wrap_up"] = saved.clone();
            if saved.is_null() { raw.as_object_mut().unwrap().remove("auto_wrap_up"); }
            cascade_server::db::settings_repo::save_orchestrator_json(c, &raw.to_string(), 1)?;
            assert_eq!(load_settings(c)?.auto_wrap_up, want);
        }
        Ok(())
    }).await.unwrap();
}
