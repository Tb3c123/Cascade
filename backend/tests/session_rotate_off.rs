//! Công tắc khẩn `CASCADE_ROTATE=0`. Đứng riêng một tệp vì biến môi trường dùng chung cho cả tiến trình.
#![cfg(unix)]
mod common;
mod rotate_rig;

use rotate_rig::rig;

#[tokio::test]
async fn switch_turns_rotation_off() {
    std::env::set_var("CASCADE_ROTATE", "0");
    let r = rig(300_000).await;
    assert!(!r.say("HOI-MOI").await.contains("Handoff"));
    assert_eq!((r.session().await.native_id.as_str(), r.segments().await.len()), ("cl-cu", 1));
    std::env::set_var("CASCADE_ROTATE", "1");
    assert!(r.say("HOI-NUA").await.contains("Cross-CLI Handoff"));
    assert_eq!((r.session().await.native_id.as_str(), r.segments().await.len()), ("cl-moi", 2));
}
