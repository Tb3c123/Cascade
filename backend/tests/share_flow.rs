mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::{new_test_app, send, setup_active_session};
use http_body_util::BodyExt;
use serde_json::json;
use tower::ServiceExt;

async fn get_raw(router: &axum::Router, url: &str, ip: &str, etag: Option<&str>) -> (StatusCode, axum::http::HeaderMap, String) {
    let mut b = Request::get(url).header("cf-connecting-ip", ip);
    if let Some(e) = etag {
        b = b.header(header::IF_NONE_MATCH, e);
    }
    let resp = router.clone().oneshot(b.body(Body::empty()).unwrap()).await.unwrap();
    let st = resp.status();
    let hdr = resp.headers().clone();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (st, hdr, String::from_utf8_lossy(&bytes).into_owned())
}

async fn post_share(app: &axum::Router, cookie: &str, csrf: &str, body: serde_json::Value) -> serde_json::Value {
    let req = Request::post("/api/shares")
        .header(header::COOKIE, cookie)
        .header("x-csrf-token", csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let (st, _, out) = send(app, req).await;
    assert_eq!(st, StatusCode::OK, "{out}");
    out
}

#[tokio::test]
async fn share_48h_sanitizes_paths_caches_revokes_and_rate_limits() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let body = json!({
        "title": "Báo cáo GĐ4",
        "source_path": ".ai/REPORT.html",
        "html": "<html><body><h1>Ok</h1><p>/mnt/disk1/Workspace/secret/a.png</p></body></html>"
    });
    let out = post_share(&app.router, &cookie, &csrf, body).await;
    let share_id = out["item"]["id"].as_str().unwrap().to_string();
    let url = out["url"].as_str().unwrap().to_string();
    assert_eq!(out["item"]["expires_at"].as_i64().unwrap() - out["item"]["created_at"].as_i64().unwrap(), 48 * 3600);

    let (st1, hdr1, raw) = get_raw(&app.router, &url, "1.2.3.4", None).await;
    assert_eq!(st1, StatusCode::OK);
    assert!(!raw.contains("/mnt/disk1/Workspace"), "lộ path máy chủ: {raw}");
    assert!(raw.contains("[shared]/a.png"), "{raw}");
    assert_eq!(hdr1.get("x-robots-tag").unwrap(), "noindex, nofollow");
    let etag = hdr1.get(header::ETAG).unwrap().to_str().unwrap().to_string();

    let (st304, _, _) = get_raw(&app.router, &url, "1.2.3.4", Some(&etag)).await;
    assert_eq!(st304, StatusCode::NOT_MODIFIED);

    for _ in 0..20 {
        let (s, _, _) = get_raw(&app.router, &url, "9.9.9.9", None).await;
        assert_eq!(s, StatusCode::OK);
    }
    let (s21, hdr21, _) = get_raw(&app.router, &url, "9.9.9.9", None).await;
    assert_eq!(s21, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(hdr21.get(header::RETRY_AFTER).unwrap(), "60");

    let del = Request::delete(format!("/api/shares/{share_id}"))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app.router, del).await.0, StatusCode::OK);
    let (gone, _, _) = get_raw(&app.router, &url, "5.6.7.8", None).await;
    assert_eq!(gone, StatusCode::GONE);
}

#[tokio::test]
async fn revoke_all_revokes_every_link_and_clears_cache() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let mut urls = Vec::new();
    let mut ids = Vec::new();
    for name in ["a", "b"] {
        let body = json!({ "title": name, "source_path": format!(".ai/{name}.html"), "html": "<p>Ok</p>" });
        let out = post_share(&app.router, &cookie, &csrf, body).await;
        urls.push(out["url"].as_str().unwrap().to_string());
        ids.push(out["item"]["id"].as_str().unwrap().to_string());
    }
    // Mở trước để nạp cache RAM, kiểm tra thu hồi có xóa cache.
    for url in &urls {
        assert_eq!(get_raw(&app.router, url, "7.7.7.7", None).await.0, StatusCode::OK);
    }

    let list = Request::get("/api/shares").header(header::COOKIE, &cookie).body(Body::empty()).unwrap();
    let (st, _, out) = send(&app.router, list).await;
    assert_eq!(st, StatusCode::OK, "{out}");
    assert_eq!(out["items"].as_array().unwrap().len(), 2, "{out}");
    // Danh sách trả đúng link đã cấp lúc tạo và link đó mở được.
    for item in out["items"].as_array().unwrap() {
        let i = ids.iter().position(|id| item["id"] == id.as_str()).unwrap();
        assert_eq!(item["url"], urls[i].as_str(), "{item}");
        assert_eq!(get_raw(&app.router, item["url"].as_str().unwrap(), "8.8.8.8", None).await.0, StatusCode::OK);
    }

    // Bản ghi từ 0.21.2 (token_enc NULL) trả url null.
    let old = ids[0].clone();
    app.db.run(move |c| Ok(c.execute("UPDATE shared_reports SET token_enc = NULL WHERE id = ?1", [old]).unwrap())).await.unwrap();
    let list = Request::get("/api/shares").header(header::COOKIE, &cookie).body(Body::empty()).unwrap();
    let (_, _, out) = send(&app.router, list).await;
    for item in out["items"].as_array().unwrap() {
        assert_eq!(item["url"].is_null(), item["id"] == ids[0].as_str(), "{item}");
    }

    let anon = Request::delete("/api/shares").body(Body::empty()).unwrap();
    assert!(send(&app.router, anon).await.0.is_client_error());

    let del = Request::delete("/api/shares")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::empty())
        .unwrap();
    let (st, _, out) = send(&app.router, del).await;
    assert_eq!(st, StatusCode::OK, "{out}");
    assert_eq!(out, json!({ "ok": true, "revoked": 2 }));
    for url in &urls {
        assert_eq!(get_raw(&app.router, url, "7.7.7.7", None).await.0, StatusCode::GONE);
    }
}

#[tokio::test]
async fn share_without_html_packs_file_and_images_from_disk() {
    let app = new_test_app();
    let (cookie, csrf, _) = setup_active_session(&app.router).await;
    let ai = app.config.workspace_root.join("Cascade/.ai");
    std::fs::create_dir_all(ai.join("shots")).unwrap();
    std::fs::write(ai.join("shots/a.png"), b"png").unwrap();
    let html = r#"<img alt="a>b" src="./shots/a.png?v=1"><IMG SRC='../.ai/shots/a.png'><img src="mat.png"><img data-src="shots/a.png">"#;
    std::fs::write(ai.join("R.html"), html).unwrap();
    let body = json!({ "title": "Đĩa", "source_path": ".ai/R.html", "workspace_id": "cascade" });
    let out = post_share(&app.router, &cookie, &csrf, body).await;
    let (st, _, raw) = get_raw(&app.router, out["url"].as_str().unwrap(), "4.4.4.4", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(raw.matches("data:image/png;base64,cG5n").count(), 2, "{raw}");
    assert!(raw.contains(r#"src="mat.png""#) && raw.contains(r#"data-src="shots/a.png""#), "{raw}");
}
