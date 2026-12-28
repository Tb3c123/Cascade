//! 0.34.0: nhiều kênh chat — quyền Host, định tuyến về kênh gốc, kênh ồn và kết quả lượt chạy.
#[allow(dead_code)]
mod common;
#[path = "rooms_channels/support.rs"]
mod support;

use axum::http::StatusCode;
use cascade_server::db::rooms::work::peer::content_hash_v2;
use common::new_test_app;
use serde_json::{json, Value};
use support::{call, room};

#[tokio::test]
async fn only_host_manages_channels_and_default_stays_open() {
    let app = new_test_app();
    let m = room(&app).await;
    let (mut live, _presence) = m.st.rooms.join(&m.id, "xem");
    let (st, ui) = m.host("POST", "channels", json!({ "name": " ui-ux ", "description": "Giao diện" })).await;
    assert_eq!((st, ui["name"].as_str(), ui["description"].as_str()), (StatusCode::CREATED, Some("ui-ux"), Some("Giao diện")), "{ui}");
    assert!(ui["archived_at"].is_null(), "{ui}");
    for bad in [json!({ "name": "a".repeat(81) }), json!({ "name": "a", "description": "b".repeat(201) }), json!({ "name": " " })] {
        assert_eq!(m.host("POST", "channels", bad).await.0, StatusCode::BAD_REQUEST);
    }
    let one = format!("{}/channels/{}", m.base, ui["id"].as_str().unwrap());
    let all = format!("{}/channels", m.base);
    assert_eq!(call(&m.r, "POST", &all, &m.peer, json!({ "name": "lén" })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(call(&m.r, "PATCH", &one, &m.peer, json!({ "name": "lén" })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(m.archive(&m.main, true).await.0, StatusCode::CONFLICT);
    assert_eq!(m.archive(&json!("ch_la"), true).await.0, StatusCode::NOT_FOUND);
    let (st, out) = m.archive(&ui["id"], true).await;
    assert!(st == StatusCode::OK && out["archived_at"].is_i64() && out["name"] == "ui-ux", "{out}");
    let snap = m.host("GET", "snapshot", json!({})).await.1;
    assert_eq!((&snap["channels"][0]["id"], &snap["channels"][1]["id"]), (&m.main, &ui["id"]), "{snap}");
    assert!(m.archive(&ui["id"], false).await.1["archived_at"].is_null());
    let mut kinds = Vec::new();
    while let Ok(e) = live.try_recv() { kinds.push(e["type"].as_str().unwrap().to_string()); }
    assert_eq!(kinds, ["presence", "channel_created", "channel_updated", "channel_updated"]);
}

#[tokio::test]
async fn routing_follows_origin_and_noisy_channel_keeps_quiet_one() {
    let app = new_test_app();
    let m = room(&app).await;
    let (quiet, noisy) = (m.channel("vắng").await, m.channel("ồn").await);
    let first = m.say(json!({ "body": "hỏi", "channel_id": quiet })).await;
    assert_eq!(first["channel_id"], quiet);
    for wrong in [noisy.clone(), json!("ch_la"), json!("")] {
        assert_eq!(m.say(json!({ "body": "đáp", "channel_id": wrong, "reply_to_id": first["id"] })).await["channel_id"], quiet);
    }
    assert_eq!(m.say(json!({ "body": "lạc", "channel_id": "ch_la" })).await["channel_id"], m.main);
    let (room_id, to) = (m.id.clone(), noisy.as_str().unwrap().to_string());
    app.db.run(move |c| Ok(c.execute(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 600)
         INSERT INTO team_messages (id, room_id, channel_id, member_id, sender_name, device_label, body, created_at, seq)
         SELECT 'spam' || i, ?1, ?2, 'x', 'x', 'x', 'ồn', 0, 100 + i FROM n", [room_id, to]).unwrap())).await.unwrap();
    let snap = m.host("GET", "snapshot", json!({})).await.1;
    let got = snap["messages"].as_array().unwrap();
    let count = |id: &Value| got.iter().filter(|x| &x["channel_id"] == id).count();
    assert_eq!((count(&noisy), count(&quiet), count(&m.main)), (500, 4, 1));
    assert_eq!((&got[0]["id"], &got[got.len() - 1]["id"]), (&first["id"], &json!("spam600")), "cũ trước");
    m.archive(&quiet, true).await;
    assert_eq!(m.say(json!({ "body": "muộn", "channel_id": quiet, "reply_to_id": first["id"] })).await["channel_id"], m.main);
}

#[tokio::test]
async fn run_results_return_to_origin_or_default() {
    let app = new_test_app();
    let m = room(&app).await;
    let ch = m.channel("backend").await;
    let ping = || m.say(json!({ "body": "Sửa API", "target_member_id": m.me, "channel_id": ch }));
    let run = |p: &Value| format!("messages/{}/run", p["id"].as_str().unwrap());
    let ok = ping().await;
    assert_eq!(m.host("POST", &run(&ok), json!({ "cli": "claude" })).await.0, StatusCode::CREATED);
    let done = m.result(0).await;
    assert_eq!((&done["channel_id"], &done["reply_to_id"]), (&ch, &ok["id"]), "{done}");
    // Lỗi: vẫn đúng kênh, không rep tin gốc.
    std::fs::write(app.root.join("fail"), "").unwrap();
    let bad = ping().await;
    m.host("POST", &run(&bad), json!({ "cli": "claude" })).await;
    let done = m.result(1).await;
    assert_eq!((&done["channel_id"], done["reply_to_id"].as_str()), (&ch, Some("")), "{done}");
    std::fs::remove_file(app.root.join("fail")).unwrap();

    // Issue giữ kênh, PATCH không đổi được, `content_hash` v2 không tính kênh.
    let (_, issue) = m.host("POST", "issues", json!({ "title": "Đổi màu", "channel_id": ch })).await;
    assert_eq!(issue["channel_id"], ch, "{issue}");
    let id = issue["id"].as_str().unwrap();
    assert_eq!(m.host("PATCH", &format!("issues/{id}"), json!({ "channel_id": m.main })).await.1["channel_id"], ch);
    let hash = content_hash_v2("issue", &m.id, id, "Đổi màu", "", "", "", "main", "branch");
    let claim = json!({ "cli": "claude", "expected_hash": hash });
    let (st, out) = m.host("POST", &format!("issues/{id}/self-claim"), claim).await;
    assert_eq!(st, StatusCode::CREATED, "{out}");
    assert_eq!(m.result(2).await["channel_id"], ch);
    assert_eq!(m.host("POST", "issues", json!({ "title": "x", "channel_id": "ch_la" })).await.1["channel_id"], "");

    // Lưu trữ kênh khi lượt đang chạy: kết quả rơi về kênh mặc định.
    std::fs::write(app.root.join("gate"), "").unwrap();
    let late = ping().await;
    m.host("POST", &run(&late), json!({ "cli": "claude" })).await;
    assert_eq!(m.archive(&ch, true).await.0, StatusCode::OK);
    std::fs::remove_file(app.root.join("gate")).unwrap();
    let done = m.result(3).await;
    assert_eq!((&done["channel_id"], &done["reply_to_id"]), (&m.main, &late["id"]), "{done}");
}
