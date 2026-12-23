mod common;
use cascade_server::db::crew_repo::{self, PlanInput};
use cascade_server::db::usage_repo::{record_usage_event, UsageEventInput};
use common::new_test_app;
use serde_json::json;

#[tokio::test]
async fn snapshot_counts_only_this_thread_since_session_start() {
    let app = new_test_app();
    app.db.run(|c| {
        for (thread, msg) in [("t1", "m1"), ("t2", "m2")] {
            c.execute("INSERT INTO threads (id, title, created_at, updated_at) VALUES (?1, 'x', 1, 1)", [thread]).unwrap();
            c.execute("INSERT INTO messages (id, thread_id, seq, run_id, role, content, status, created_at)
                       VALUES (?1, ?2, 1, 'r', 'assistant', '', 'complete', 1)", [msg, thread]).unwrap();
        }
        let plan: PlanInput = serde_json::from_value(json!({ "title": "Usage",
            "members": [{ "role": "backend", "cli": "claude" }] })).unwrap();
        crew_repo::propose(c, "t1", plan, 100)?;
        let empty = crew_repo::get_latest(c, "t1")?.unwrap().usage;
        assert_eq!((empty.runs, empty.cost_usd, empty.by_cli.len()), (0, 0.0, 0));

        // (khóa, cli, message, thời điểm, input, output, micro USD)
        let events = [
            ("a", "claude", Some("m1"), 100, 10, 5, 1_000_000),
            ("b", "codex", Some("m1"), 101, 100, 50, 250_000),
            ("c", "codex", Some("m1"), 102, 1, 1, 250_000),
            ("truoc-phien", "claude", Some("m1"), 99, 999, 999, 9_000_000),
            ("thread-khac", "claude", Some("m2"), 101, 999, 999, 9_000_000),
            ("khong-tin", "agy", None, 101, 999, 999, 9_000_000),
        ];
        for (source_key, cli, message_id, observed_at, input_tokens, output_tokens, cost_micro_usd) in events {
            record_usage_event(c, &UsageEventInput { cli, model: "", source: "stream", source_key,
                message_id, observed_at, input_tokens, output_tokens, cost_micro_usd })?;
        }
        let usage = crew_repo::get_latest(c, "t1")?.unwrap().usage;
        assert_eq!((usage.runs, usage.input_tokens, usage.output_tokens, usage.cost_usd), (3, 111, 56, 1.5));
        let by_cli: Vec<_> = usage.by_cli.iter().map(|u| (u.cli.as_str(), u.runs, u.tokens, u.cost_usd)).collect();
        assert_eq!(by_cli, [("codex", 2, 152, 0.5), ("claude", 1, 15, 1.0)]);
        Ok(())
    }).await.unwrap();
}
