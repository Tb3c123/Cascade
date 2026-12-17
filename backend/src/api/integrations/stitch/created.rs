//! Theo dõi đầu ra của CLI để nhớ dự án Stitch mà agent vừa tạo bằng `create_project`.
use super::autolink::extract_project_id;
use super::project::ws_file;
use crate::config::AppConfig;
use serde_json::Value;
use std::fs;

const TOOL: &str = "create_project";
const FILE: &str = "stitch_created";

/// claude trả kết quả ở dòng sau, chỉ kèm mã lần gọi, nên phải nhớ mã đó.
#[derive(Default)]
pub struct CreateWatch { pending: Vec<String> }

impl CreateWatch {
    pub fn feed(&mut self, line: &str) -> Option<String> {
        if let Some(at) = self.pending.iter().position(|id| line.contains(&format!("\"tool_use_id\":\"{id}\""))) {
            self.pending.remove(at);
            return extract_project_id(line);
        }
        if !line.contains(TOOL) { return None; }
        let v: Value = serde_json::from_str(line).ok()?;
        let is_tool = |x: &Value| x.as_str().is_some_and(|n| n.ends_with(TOOL));
        for item in v.pointer("/message/content").and_then(Value::as_array).into_iter().flatten() {
            if item["type"] == "tool_use" && is_tool(&item["name"]) { self.pending.extend(item["id"].as_str().map(String::from)); }
        }
        // codex và agy để tên công cụ và kết quả chung một dòng.
        let same_line = is_tool(&v["item"]["tool"]) || is_tool(&v["step_update"]["tool_name"]) || is_tool(&v["tool_name"]);
        if same_line { extract_project_id(line) } else { None }
    }

    /// Đọc một dòng đầu ra; thấy dự án mới thì ghi lại cho workspace.
    pub fn record(&mut self, config: &AppConfig, ws: Option<&str>, line: &str) {
        let Some(id) = self.feed(line) else { return };
        let Some(path) = ws_file(config, ws, FILE) else { return };
        if let Some(dir) = path.parent() { let _ = fs::create_dir_all(dir); }
        let _ = fs::write(path, id);
    }
}

pub fn last_created(config: &AppConfig, ws: &str) -> Option<String> {
    let id = fs::read_to_string(ws_file(config, Some(ws), FILE)?).ok()?.trim().to_string();
    (!id.is_empty()).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::CreateWatch;

    #[test]
    fn claude_result_is_matched_by_call_id() {
        let mut w = CreateWatch::default();
        assert_eq!(w.feed(r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"tu_1","name":"mcp__stitch__create_project","input":{}}]}}"#), None);
        assert_eq!(w.feed(r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"tu_9","content":"projects/99999999999"}]}}"#), None);
        assert_eq!(w.feed(r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"tu_1","content":"{\"name\":\"projects/12345678901\"}"}]}}"#).as_deref(), Some("12345678901"));
    }

    #[test]
    fn codex_and_agy_use_one_line_and_chatter_is_ignored() {
        let mut w = CreateWatch::default();
        assert_eq!(w.feed(r#"{"type":"item.completed","item":{"type":"mcp_tool_call","tool":"create_project","result":"projects/12345678901"}}"#).as_deref(), Some("12345678901"));
        assert_eq!(w.feed(r#"{"type":"step_update","step_update":{"tool_name":"create_project","output":"projects/22345678901"}}"#).as_deref(), Some("22345678901"));
        assert_eq!(w.feed(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"gọi create_project cho projects/12345678901"}]}}"#), None);
    }
}
