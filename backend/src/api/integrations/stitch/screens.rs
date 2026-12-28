//! Dò màn hình Stitch theo mã được nhắc trong chat, vì `list_screens` của Stitch có lúc trả rỗng dù màn hình đã có.
use super::{call_stitch_mcp, project::{load_stitch_link, normalize_id, save_link, StitchLink}};
use crate::config::AppConfig;
use crate::error::AppError;
use crate::state::AppState;
use futures_util::future::join_all;
use rusqlite::params;
use serde_json::{json, Value};
use std::future::Future;

const MAX_SCREENS: usize = 16;

/// Các mã màn hình (32 ký tự hex) đứng sau `screens/`, kèm ID dự án nếu viết dạng `projects/<số>/screens/`.
fn mentions(text: &str) -> Vec<(Option<&str>, String)> {
    let mut out = Vec::new();
    for (at, mark) in text.match_indices("screens/") {
        let id: String = text[at + mark.len()..].chars().take_while(char::is_ascii_hexdigit).collect();
        if id.len() != 32 { continue; }
        let owner = text[..at].strip_suffix('/').and_then(|head| {
            let (rest, num) = head.rsplit_once('/')?;
            (rest.ends_with("projects") && !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit())).then_some(num)
        });
        out.push((owner, id.to_lowercase()));
    }
    out
}

/// Mã thuộc dự án đang xem, giữ thứ tự và bỏ trùng; mã rút gọn bị loại nếu từng gắn với dự án khác.
pub fn project_screen_ids(texts: &[String], project_id: &str) -> Vec<String> {
    let all: Vec<(Option<&str>, String)> = texts.iter().flat_map(|t| mentions(t)).collect();
    let own = |id: &String| all.iter().any(|(o, i)| i == id && *o == Some(project_id));
    let foreign = |id: &String| all.iter().any(|(o, i)| i == id && o.is_some_and(|o| o != project_id));
    let mut out: Vec<String> = Vec::new();
    for (owner, id) in &all {
        let ok = owner.is_none_or(|o| o == project_id) && (own(id) || !foreign(id));
        if ok && !out.contains(id) { out.push(id.clone()); }
    }
    out
}

fn recent_texts(conn: &rusqlite::Connection, ws: &str) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT m.content FROM messages m JOIN threads t ON t.id = m.thread_id
         WHERE t.workspace_id = ?1 AND m.content LIKE '%screens/%' ORDER BY m.created_at DESC LIMIT 40",
    ).map_err(|e| AppError::Internal(e.to_string()))?;
    let rows = stmt.query_map(params![ws], |r| r.get::<_, String>(0)).map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(rows.flatten().collect())
}

/// Liên kết đang lưu, chỉ khi vẫn trỏ đúng dự án `project_id`.
pub(super) fn link_for(config: &AppConfig, ws: &str, project_id: &str) -> Option<StitchLink> {
    load_stitch_link(config, Some(ws)).filter(|l| normalize_id(&l.stitch_project_id) == project_id)
}

/// Bỏ những mã đã có trong danh sách Stitch trả về.
fn missing(ids: Vec<String>, listed: &[Value]) -> Vec<String> {
    let has = |id: &str| listed.iter().any(|s| s["name"].as_str().is_some_and(|n| n.ends_with(id)));
    ids.into_iter().filter(|id| !has(id)).collect()
}

/// Gộp mã trong chat với mã đã lưu, hỏi Stitch từng màn hình chưa được liệt kê, nhớ lại mã còn dùng được.
pub async fn discover(st: &AppState, ws: Option<&str>, key: &str, project_id: &str, listed: &[Value]) -> Vec<Value> {
    let Some(ws) = ws.filter(|w| !w.is_empty() && !w.contains('/') && !w.contains("..")).map(String::from) else { return vec![] };
    let texts = st.db.run({ let ws = ws.clone(); move |c| recent_texts(c, &ws) }).await.unwrap_or_default();
    let seen = project_screen_ids(&texts, project_id);
    resolve(&st.config, &ws, project_id, seen, listed, |id| async move {
        call_stitch_mcp(key, "get_screen", json!({ "name": format!("projects/{project_id}/screens/{id}") })).await
    }).await
}

/// Mã mới trong chat đứng trước mã đã lưu; lỗi của `get_screen` không làm mất mã đã lưu.
async fn resolve<F, Fut>(config: &AppConfig, ws: &str, project_id: &str, seen: Vec<String>, listed: &[Value], fetch: F) -> Vec<Value>
where F: Fn(String) -> Fut, Fut: Future<Output = Result<Value, AppError>> {
    let mut ids = seen;
    for id in link_for(config, ws, project_id).map(|l| l.screen_ids).unwrap_or_default() {
        if !ids.contains(&id) { ids.push(id); }
    }
    let mut ids = missing(ids, listed);
    ids.truncate(MAX_SCREENS);
    let results = join_all(ids.iter().cloned().map(fetch)).await;
    let (mut good, mut shown) = (Vec::new(), Vec::new());
    for (id, res) in ids.into_iter().zip(results) {
        if let Ok(v) = res { if v["screenshot"].is_object() { good.push(id); shown.push(v); } }
    }
    // Đọc lại sau khi tải: người dùng có thể vừa đổi sang dự án khác.
    if let Some(mut link) = link_for(config, ws, project_id) {
        let mut kept = good;
        for id in &link.screen_ids { if !kept.contains(id) { kept.push(id.clone()); } }
        kept.truncate(MAX_SCREENS);
        if link.screen_ids != kept {
            link.screen_ids = kept;
            let _ = save_link(config, ws, &link);
        }
    }
    shown
}

#[cfg(test)]
#[path = "screens_tests.rs"]
mod tests;
