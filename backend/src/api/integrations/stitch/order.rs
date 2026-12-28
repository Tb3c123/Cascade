//! Thứ tự hiển thị màn hình: thấy lần đầu càng gần đây càng đứng trước, nhắc lại không đảo chỗ.
use super::{project::save_link, screens::link_for};
use crate::config::AppConfig;
use serde_json::Value;

const MAX_ORDER: usize = 500;

fn screen_id(v: &Value) -> Option<&str> {
    v["name"].as_str()?.rsplit_once("screens/").map(|(_, id)| id)
}

/// Gộp `discovered` + `listed`, chèn mã chưa từng thấy lên đầu `screen_order` rồi sắp theo đó.
pub fn arrange(config: &AppConfig, ws: Option<&str>, project_id: &str, discovered: Vec<Value>, listed: Vec<Value>) -> Vec<Value> {
    let mut all = discovered;
    all.extend(listed);
    let Some((ws, mut link)) = ws.and_then(|w| Some((w, link_for(config, w, project_id)?))) else { return all };
    let mut order: Vec<String> = Vec::new();
    for id in all.iter().filter_map(screen_id) {
        if !link.screen_order.iter().chain(&order).any(|o| o == id) { order.push(id.into()); }
    }
    let changed = !order.is_empty();
    order.append(&mut link.screen_order);
    order.truncate(MAX_ORDER);
    all.sort_by_key(|v| screen_id(v).and_then(|id| order.iter().position(|o| o == id)).unwrap_or(usize::MAX));
    if changed {
        link.screen_order = order;
        let _ = save_link(config, ws, &link);
    }
    all
}
