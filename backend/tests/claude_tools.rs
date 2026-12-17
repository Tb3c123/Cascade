//! claude báo công cụ chạy xong ở dòng `user`/`tool_result`, chỉ kèm mã lần gọi.

use cascade_server::runner::{claude::parse_line, CliEvent};

#[test]
fn tool_result_closes_the_matching_call() {
    let ok = parse_line(r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"tu_1","content":"xong"}]}}"#);
    assert!(matches!(ok.as_slice(), [CliEvent::Tool { tool_id, name, phase, .. }] if tool_id == "tu_1" && name.is_empty() && phase == "completed"));

    let bad = parse_line(r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"tu_2","is_error":true}]}}"#);
    assert!(matches!(bad.as_slice(), [CliEvent::Tool { tool_id, phase, .. }] if tool_id == "tu_2" && phase == "error"));

    assert!(parse_line(r#"{"type":"user","message":{"content":"chỉ là chữ"}}"#).is_empty());
}
