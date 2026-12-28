use super::{allowed_host, asset_image, image_of, valid_file_name};
use serde_json::json;

#[test]
fn file_names() {
    assert!(valid_file_name("projects/5746122253632643544/files/73e79b6e1c5541f7aed825b788976b4e"));
    assert!(valid_file_name("projects/1/files/Ab_9-z"));
    for bad in ["projects/1/files/../../x", "projects/1/files/..", "projects/a/files/ab", "projects/1/files/", "projects/1/files/a%2F", "projects/1/files/a?x"] {
        assert!(!valid_file_name(bad), "{bad}");
    }
}

#[test]
fn old_and_new_image_shapes() {
    assert_eq!(image_of(&json!({ "content": [{ "type": "image", "data": "QUJD", "mimeType": "image/jpeg" }] })), Some(("image/jpeg".into(), "QUJD".into())));
    let old = json!({ "content": [{ "type": "text", "text": "{\"image\":\"QUJD\",\"image_metadata\":{\"mime_type\":\"image/webp\"}}" }] });
    assert_eq!(image_of(&old), Some(("image/webp".into(), "QUJD".into())));
    let new = json!({ "content": [
        { "type": "text", "text": "{}" },
        { "type": "text", "text": "ghi chú" },
        { "type": "text", "text": "{\"dataString\":\"QUJD\",\"imageMetadata\":{\"mimeType\":\"image/jpeg\"}}" }
    ] });
    assert_eq!(image_of(&new), Some(("image/jpeg".into(), "QUJD".into())));
    assert_eq!(image_of(&json!({ "content": [{ "type": "text", "text": "{}" }] })), None);
}

#[test]
fn asset_accepts_json_and_safe_images_only() {
    let body = br#"{"dataString":"QUJD","imageMetadata":{"mime_type":"image/webp"}}"#.to_vec();
    for ct in ["application/json; charset=UTF-8", "application/octet-stream"] {
        assert_eq!(asset_image(ct, body.clone()), Some(("image/webp", b"ABC".to_vec())), "{ct}");
    }
    assert_eq!(asset_image("image/png", b"raw".to_vec()), Some(("image/png", b"raw".to_vec())));
    assert_eq!(asset_image("image/svg+xml", b"<svg/>".to_vec()), None);
    assert_eq!(asset_image("application/json", br#"{"dataString":"QUJD","imageMetadata":{"mimeType":"image/svg+xml"}}"#.to_vec()), None);
    assert_eq!(asset_image("image/png", vec![0; 8 * 1024 * 1024 + 1]), None);
}

#[test]
fn only_google_asset_hosts_over_https() {
    assert!(allowed_host("https://lh3.googleusercontent.com/aida/abc").is_some());
    assert!(allowed_host("https://stitch.googleapis.com/v1/x?y=1").is_some());
    assert!(allowed_host("http://lh3.googleusercontent.com/a").is_none());
    assert!(allowed_host("https://lh3.googleusercontent.com.evil.com/a").is_none());
    assert!(allowed_host("https://evil.com/?u=lh3.googleusercontent.com").is_none());
    assert!(allowed_host("https://stitch.googleapis.com@evil.com/a").is_none());
}
