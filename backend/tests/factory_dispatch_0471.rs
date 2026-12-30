//! 0.47.1: điều lệnh Trao đổi → Factory, khóa 1 Factory / cây mã, thẻ ngược và gợi ý theo phòng.
mod common;
mod delegate_rig;
mod factory_rig_0470;
mod factory_rig_0471;
use axum::http::StatusCode;
use cascade_server::db::{run_repo, thread_repo, Db};
use cascade_server::orchestrator::handshake::build_turn_prompt;
use cascade_server::session::header;
use factory_rig_0471::{dispatch, one, propose, repo, setup, PLAN};
use serde_json::{json, Value};

#[tokio::test]
async fn dispatch_moves_the_plan_once_and_keeps_the_source() {
    let p = setup().await;
    let sid = propose(&p, "goc", PLAN).await;
    let (_, list) = p.api("GET", "/api/threads", None).await;
    let goc = list["items"].as_array().unwrap().iter().find(|t| t["id"] == "goc").unwrap();
    assert_eq!((&goc["workflow"], &goc["factory_badge"]["status"], &goc["factory_badge"]["gate"]),
        (&json!("chat"), &json!("proposed"), &json!("plan_approval")), "{goc}");

    let (code, out) = dispatch(&p, "goc", json!({ "brief": "ưu tiên backend" })).await;
    assert_eq!(code, StatusCode::OK, "{out}");
    let (thread, factory) = (&out["thread"], &out["factory"]);
    let id = thread["id"].as_str().unwrap();
    assert_eq!((&out["created"], &thread["workflow"], &thread["parent_thread_id"]), (&json!(true), &json!("factory"), &Value::Null));
    assert_eq!((&factory["thread_id"], &factory["source_thread_id"], &factory["status"], &factory["gate"]),
        (&thread["id"], &json!("goc"), &json!("active"), &Value::Null), "{factory}");
    assert_eq!(factory["plan"]["milestones"][0]["status"], "in_progress");
    assert!(factory["plan"]["locked_at"].is_i64());
    let copy = std::path::PathBuf::from(factory["plan_snapshot_path"].as_str().unwrap());
    assert_eq!(copy, p.r.app.config.data_dir.join(format!("factory-plans/{sid}.html")));
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "<h1>Kế hoạch</h1>");
    let (_, msgs) = p.api("GET", &format!("/api/threads/{id}/messages"), None).await;
    let first = &msgs["messages"].as_array().or(msgs["items"].as_array()).unwrap()[0];
    let text = first["content"].as_str().unwrap();
    assert!(first["role"] == "user" && text.len() <= 4000, "{}", text.len());
    assert!(text.contains("goc") && text.contains(copy.to_str().unwrap()) && text.contains("M1"), "{text}");
    assert_eq!(one::<i64>(&p, "SELECT pinned_at FROM threads WHERE id = 'goc'").await, 5);
    assert_eq!(one::<bool>(&p, "SELECT crew_json IS NOT NULL AND source_seq = 1 FROM crew_sessions").await, true);

    for body in [json!({}), json!({ "session_id": sid }), json!({ "worktree": true })] {
        let (code, again) = dispatch(&p, "goc", body).await;
        assert_eq!((code, &again["created"], &again["thread"]["id"]), (StatusCode::OK, &json!(false), &thread["id"]), "{again}");
    }
    assert_eq!(one::<i64>(&p, "SELECT COUNT(*) FROM threads WHERE workflow = 'factory'").await, 1);
    assert_eq!(dispatch(&p, id, json!({ "session_id": "crew_khong" })).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn one_factory_per_tree_unless_worktree_and_cards_follow_status() {
    let p = setup().await;
    propose(&p, "goc", PLAN).await;
    let (_, a) = dispatch(&p, "goc", json!({})).await;
    let first = a["thread"]["id"].as_str().unwrap().to_string();
    let second = propose(&p, "chat2", "../../ngoai.html").await;
    let (code, out) = dispatch(&p, "chat2", json!({})).await;
    assert_eq!((code, &out["code"]), (StatusCode::CONFLICT, &json!("factory_tree_busy")), "{out}");
    assert_eq!(one::<i64>(&p, "SELECT COUNT(*) FROM threads WHERE workflow = 'factory'").await, 1);

    let (code, b) = dispatch(&p, "chat2", json!({ "worktree": true })).await;
    assert_eq!(code, StatusCode::OK, "{b}");
    assert_eq!((&b["factory"]["session_id"], &b["factory"]["plan_snapshot_path"]), (&json!(second), &Value::Null));
    assert!(b["thread"]["worktree_branch"].is_string() && b["thread"]["workspace_path"] != repo(&p).to_str().unwrap(), "{b}");

    let cards = |who: &'static str| p.api("GET", who, None);
    let (_, list) = cards("/api/threads/goc/dispatches").await;
    assert_eq!((&list[0]["target_thread_id"], &list[0]["status"], &list[0]["round"]), (&json!(first), &json!("active"), &json!(1)), "{list}");
    assert!(list.as_array().unwrap().len() == 1 && list[0]["goal"].as_str().unwrap().starts_with("mục tiêu"));
    factory_rig_0471::sql(&p, format!("UPDATE crew_sessions SET gate = 'pre_commit' WHERE thread_id = '{first}'")).await;
    assert_eq!(cards("/api/threads/goc/dispatches").await.1[0]["status"], "waiting_po");
    let uri = format!("/api/threads/{first}/factory/action");
    let done = p.api("POST", &uri, Some(json!({ "session_id": a["factory"]["session_id"], "action": "accept" }))).await;
    assert_eq!(done.0, StatusCode::OK, "{}", done.1);
    let (_, list) = cards("/api/threads/goc/dispatches").await;
    assert_eq!((&list[0]["status"], &list[0]["gate"]), (&json!("done"), &Value::Null), "{list}");
    propose(&p, "goc", PLAN).await;
    assert_eq!(dispatch(&p, "goc", json!({})).await.1["created"], true, "cây mã đã rảnh");
}

#[tokio::test]
async fn header_follows_workflow_and_old_inserts_still_work() {
    let p = setup().await;
    // `setup` chèn Thread theo kiểu 0.47.0 (không có cột mới): mặc định là phòng Trao đổi.
    let cfg = p.r.app.config.clone();
    let reopened = Db::open(&cfg.db_path).unwrap();
    let mut row = reopened.run(|c| thread_repo::get_thread(c, "chat2")).await.unwrap().unwrap();
    assert_eq!(row.workflow, "chat");
    let chat = header::build(&row, &cfg, "claude");
    assert!(chat.contains("Phòng Trao đổi") && chat.contains("Duyệt & chuyển sang Factory"), "{chat}");
    assert!(!chat.contains("Điều phối (bắt buộc)"));
    row.workflow = "factory".into();
    let factory = header::build(&row, &cfg, "claude");
    assert!(factory.contains("Điều phối (bắt buộc)") && !factory.contains("Phòng Trao đổi"), "{factory}");
}

#[tokio::test]
async fn lead_first_prompt_keeps_the_whole_directive() {
    let p = setup().await;
    let goal = format!("GOAL-DAU {} GOAL-CUOI", "mục tiêu ".repeat(85));
    let list: Vec<Value> = (1..=6).map(|i| json!({ "id": format!("M{i}"), "title": format!("Mốc số {i}"), "stage": "dev",
        "acceptance": format!("{} HET-M{i}", "đạt ".repeat(30)) })).collect();
    let body = json!({ "thread_id": "goc", "title": "Kế hoạch dài", "goal": goal, "plan_path": PLAN, "milestones": list });
    assert_eq!(p.r.post("/internal/factory/propose", body).await.0, StatusCode::OK);
    let (code, out) = dispatch(&p, "goc", json!({})).await;
    assert_eq!(code, StatusCode::OK, "{out}");
    let id = out["thread"]["id"].as_str().unwrap().to_string();
    let copy = out["factory"]["plan_snapshot_path"].as_str().unwrap();
    let (thread, recent) = p.r.app.db.run(move |c| {
        Ok((thread_repo::get_thread(c, &id)?.unwrap(), run_repo::recent_messages(c, &id, None, 40)?))
    }).await.unwrap();
    let packet = recent[0].content.clone();
    assert!(packet.chars().count() > 2000, "{}", packet.chars().count());
    for cli in ["claude", "agy", "codex"] {
        let (prompt, handoff) = build_turn_prompt(&thread, &p.r.app.config, cli, &[], &recent, "Bắt đầu làm");
        assert!(prompt.contains(&packet) && prompt.contains(&goal) && prompt.contains(copy), "{cli}: {prompt}");
        for i in 1..=6 { assert!(prompt.contains(&format!("- M{i} [dev] Mốc số {i}")) && prompt.contains(&format!("HET-M{i}")), "{cli} M{i}"); }
        assert!(prompt.contains("Gói điều lệnh kế hoạch PO đã duyệt"), "{cli}: {prompt}");
        assert_eq!(prompt.matches("GOAL-DAU").count(), 1, "{cli}: không chép lặp");
        assert!(handoff.is_some() && prompt.ends_with("[Yêu cầu hiện tại]\nBắt đầu làm"));
    }
    // Phiên CLI mới sau vài lượt (đổi CLI, xoay phiên) vẫn nhận đủ gói, đúng một lần.
    let mut later = recent.clone();
    for seq in 2..=9 {
        let mut m = recent[0].clone();
        (m.seq, m.run_id, m.content) = (seq, format!("run_{seq}"), format!("LUOT-{seq}"));
        later.push(m);
    }
    let (prompt, _) = build_turn_prompt(&thread, &p.r.app.config, "codex", &[], &later, "Tiếp");
    assert!(prompt.contains(&packet) && prompt.matches("GOAL-DAU").count() == 1, "{prompt}");
}
