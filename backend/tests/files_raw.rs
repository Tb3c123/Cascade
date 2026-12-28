mod common;

use axum::body::Body;
use axum::http::{header, HeaderMap, Request, StatusCode};
use common::{new_test_app, setup_active_session};
use http_body_util::BodyExt;
use std::fs;
use tower::ServiceExt;

const URL: &str = "/api/files/raw?path=HomeNas/pic.png";

async fn get(router: &axum::Router, cookie: &str, if_none_match: Option<&str>) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut req = Request::get(URL).header(header::COOKIE, cookie);
    if let Some(tag) = if_none_match {
        req = req.header(header::IF_NONE_MATCH, tag);
    }
    let resp = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes().to_vec();
    (status, headers, bytes)
}

#[tokio::test]
async fn raw_image_sends_etag_and_answers_304_until_file_changes() {
    let app = new_test_app();
    let (cookie, _, _) = setup_active_session(&app.router).await;
    let file = app.config.workspace_root.join("HomeNas/pic.png");
    fs::write(&file, b"png-v1").unwrap();

    let (status, headers, body) = get(&app.router, &cookie, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, b"png-v1");
    assert_eq!(headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(headers[header::CACHE_CONTROL], "private, max-age=60, must-revalidate");
    let etag = headers[header::ETAG].to_str().unwrap().to_string();

    for tag in [etag.clone(), format!("\"other\", W/{etag}")] {
        let (status, headers, body) = get(&app.router, &cookie, Some(&tag)).await;
        assert_eq!(status, StatusCode::NOT_MODIFIED, "{tag}");
        assert!(body.is_empty());
        assert_eq!(headers[header::ETAG], etag.as_str());
        assert_eq!(headers[header::CACHE_CONTROL], "private, max-age=60, must-revalidate");
    }

    fs::write(&file, b"png-version-2").unwrap();
    let (status, headers, body) = get(&app.router, &cookie, Some(&etag)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, b"png-version-2");
    assert_ne!(headers[header::ETAG], etag.as_str());

    let (status, _, _) = get(&app.router, "", Some("*")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn raw_html_is_served_sandboxed() {
    let app = new_test_app();
    let (cookie, _, _) = setup_active_session(&app.router).await;
    fs::write(app.config.workspace_root.join("HomeNas/report.html"), b"<h1>ok</h1>").unwrap();

    let req = Request::get("/api/files/raw?path=HomeNas/report.html").header(header::COOKIE, &cookie);
    let resp = app.router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let headers = resp.headers();
    assert_eq!(headers[header::CONTENT_TYPE], "text/html; charset=utf-8");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    let csp = headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(csp.starts_with("sandbox allow-scripts;") && !csp.contains("allow-same-origin"), "{csp}");
}

#[tokio::test]
async fn raw_svg_is_served_without_scripts() {
    let app = new_test_app();
    let (cookie, _, _) = setup_active_session(&app.router).await;
    fs::write(app.config.workspace_root.join("HomeNas/icon.svg"), b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();

    let req = Request::get("/api/files/raw?path=HomeNas/icon.svg").header(header::COOKIE, &cookie);
    let resp = app.router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let headers = resp.headers();
    assert_eq!(headers[header::CONTENT_TYPE], "image/svg+xml");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    let csp = headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(csp.starts_with("sandbox;") && !csp.contains("allow-scripts"), "{csp}");
}
