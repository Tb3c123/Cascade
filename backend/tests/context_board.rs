//! Bảng ngữ cảnh: đo token agy, mức nhắc và khả năng nén theo CLI, chat mới 0 token, mặc định Wrap-up.
mod common;

use axum::body::Body;
use axum::http::{header, Request};
use cascade_server::db::{cli_session_repo as repo, run_repo};
use cascade_server::orchestrator::{handoff_prompt::MARKER, settings::{load_settings, OrchestratorSettings}};
use cascade_server::runner::RunSpec;
use cascade_server::session::context_size::{measure, measure_agy, with_levels, ContextGuardConfig};
use cascade_server::storage::preview::transcript_path;
use common::{new_test_app, send, setup_active_session};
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

#[tokio::test]
async fn zero_cost_opens_a_chat_without_asking_the_cli() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let post = |uri: String, body: Value| Request::post(uri).header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie).header("x-csrf-token", &csrf).body(Body::from(body.to_string())).unwrap();
    let (_, _, thread) = send(&app.router, post("/api/threads".into(), json!({ "title": "Gốc" }))).await;
    let id = thread["id"].as_str().unwrap().to_string();
    let dir = PathBuf::from(thread["workspace_path"].as_str().unwrap());
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap().success());
    for n in 0..30 { fs::write(dir.join(format!("tep{n:02}.txt")), "x").unwrap(); }
    let runs = app.config.data_dir.join("runs").join(&id);
    fs::create_dir_all(&runs).unwrap();
    let long = |tag: &str| (0..80).map(|n| format!("{tag} {n}\n\n")).collect::<String>();
    fs::write(runs.join("handoff_note.md"), long("ghi chú")).unwrap();
    let tid = id.clone();
    app.db.run(move |c| {
        for (n, (ask, reply)) in [("làm việc A".to_string(), long("đáp")), ("[Wrap-up] viết".into(), "~~~handoff\nkhối của CLI\n~~~".into())].into_iter().enumerate() {
            let (_, mid, _) = run_repo::begin_turn(c, &tid, &format!("r{n}"), &ask, "claude", 1)?;
            run_repo::finish_assistant_message(c, &mid, "claude", &reply, "complete", 1)?;
        }
        Ok(())
    }).await.unwrap();
    let (_, _, done) = send(&app.router, post(format!("/api/threads/{id}/rollover"), json!({ "prepare": true, "zero_cost": true }))).await;
    assert!(done["new_thread"]["id"].is_string() && done["needs_handoff"].is_null(), "{done}");
    let prompt = done["handoff_prompt"].as_str().unwrap();
    assert!(prompt.starts_with(MARKER) && prompt.lines().count() <= 60, "{prompt}");
    for part in ["làm việc A", "ghi chú 79", "git status --short", "?? tep"] { assert!(prompt.contains(part), "thiếu {part}: {prompt}"); }
    assert!(!prompt.starts_with(&format!("{MARKER}\nkhối của CLI")), "phải dùng bản ghép sẵn: {prompt}");
}
