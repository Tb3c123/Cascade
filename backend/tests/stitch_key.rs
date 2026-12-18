//! Khóa Stitch: tệp cũ chữ thường được chuyển vào danh mục MCP (mã hóa) ở lần đọc đầu, rồi xóa khỏi tệp cũ.

#[allow(dead_code)]
mod common;

use cascade_server::mcp::stitch_key::{hint, load_key, save_key};
use std::fs;

#[test]
fn legacy_key_migrates_encrypted() {
    std::env::remove_var("STITCH_API_KEY");
    let app = common::new_test_app();
    let c = &app.config;
    fs::create_dir_all(&c.data_dir).unwrap();
    assert_eq!(load_key(c), "");
    fs::write(c.data_dir.join("stitch_config.json"), r#"{"api_key":"AIzaTESTSTITCH1234"}"#).unwrap();

    assert_eq!(load_key(c), "AIzaTESTSTITCH1234");
    assert_eq!(fs::read_to_string(c.data_dir.join("stitch_config.json")).unwrap(), "{}", "xóa khóa khỏi tệp cũ");
    assert!(!fs::read_to_string(c.data_dir.join("mcp.json")).unwrap().contains("TESTSTITCH"), "đã mã hóa");
    assert_eq!(hint(c).as_deref(), Some("…1234"));
    assert_eq!(load_key(c), "AIzaTESTSTITCH1234", "đọc lại từ danh mục");

    save_key(c, "  ").unwrap();
    assert_eq!(load_key(c), "");
    assert_eq!(hint(c), None);
}
