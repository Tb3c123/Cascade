//! Dò màn hình Stitch theo mã được nhắc trong chat, vì `list_screens` của Stitch có lúc trả rỗng dù màn hình đã có.
use super::{call_stitch_mcp, load_stitch_link, project::save_link};
use crate::error::AppError;
use crate::state::AppState;
use futures_util::future::join_all;
use rusqlite::params;
use serde_json::{json, Value};

const MAX_SCREENS: usize = 16;

/// Mã màn hình (32 ký tự hex) đứng sau `screens/`, giữ thứ tự xuất hiện và bỏ trùng.
pub fn extract_screen_ids(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in text.split("screens/").skip(1) {
        let id: String = part.chars().take_while(char::is_ascii_hexdigit).collect();
        if id.len() == 32 && !out.contains(&id) { out.push(id.to_lowercase()); }
    }
    out
}

fn recent_ids(conn: &rusqlite::Connection, ws: &str) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT m.content FROM messages m JOIN threads t ON t.id = m.thread_id
         WHERE t.workspace_id = ?1 AND m.content LIKE '%screens/%' ORDER BY m.created_at DESC LIMIT 40",
    ).map_err(|e| AppError::Internal(e.to_string()))?;
    let rows = stmt.query_map(params![ws], |r| r.get::<_, String>(0)).map_err(|e| AppError::Internal(e.to_string()))?;
    let mut out: Vec<String> = Vec::new();
    for text in rows.flatten() {
        for id in extract_screen_ids(&text) { if !out.contains(&id) { out.push(id); } }
    }
    Ok(out)
}

/// Bỏ những mã đã có trong danh sách Stitch trả về.
fn missing(ids: Vec<String>, listed: &[Value]) -> Vec<String> {
    let has = |id: &str| listed.iter().any(|s| s["name"].as_str().is_some_and(|n| n.ends_with(id)));
    ids.into_iter().filter(|id| !has(id)).collect()
}

/// Gộp mã đã lưu với mã thấy trong chat, hỏi Stitch từng màn hình chưa được liệt kê, nhớ lại mã còn dùng được.
pub async fn discover(st: &AppState, ws: Option<&str>, key: &str, project_id: &str, listed: &[Value]) -> Vec<Value> {
    let Some(ws) = ws.filter(|w| !w.is_empty() && !w.contains('/') && !w.contains("..")).map(String::from) else { return vec![] };
    let mut ids = load_stitch_link(&st.config, Some(&ws)).map(|l| l.screen_ids).unwrap_or_default();
    let seen = st.db.run({ let ws = ws.clone(); move |c| recent_ids(c, &ws) }).await.unwrap_or_default();
    for id in seen { if !ids.contains(&id) { ids.push(id); } }
    let mut ids = missing(ids, listed);
    ids.truncate(MAX_SCREENS);
    let calls = ids.iter().map(|id| call_stitch_mcp(key, "get_screen", json!({ "name": format!("projects/{project_id}/screens/{id}") })));
    let results = join_all(calls).await;
    let (mut good, mut shown) = (Vec::new(), Vec::new());
    for (id, res) in ids.into_iter().zip(results) {
        if let Ok(v) = res { if v["screenshot"].is_object() { good.push(id); shown.push(v); } }
    }
    if let Some(mut link) = load_stitch_link(&st.config, Some(&ws)) {
        if link.screen_ids != good {
            link.screen_ids = good;
            let _ = save_link(&st.config, &ws, &link);
        }
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::{extract_screen_ids, missing};
    use serde_json::json;

    #[test]
    fn keeps_only_unlisted_ids() {
        let listed = [json!({ "name": "projects/1/screens/aa" })];
        assert_eq!(missing(vec!["aa".into(), "bb".into()], &listed), vec!["bb"]);
        assert_eq!(missing(vec!["aa".into()], &[]), vec!["aa"]);
    }

    #[test]
    fn finds_full_screen_ids_only() {
        let t = "projects/5746122253632643544/screens/4180a894f54346ffa7390f87281a68bf và screens/f19a6130bda24d2fae02a388802d8b63, screens/abc, screens/4180a894f54346ffa7390f87281a68bf";
        assert_eq!(extract_screen_ids(t), vec!["4180a894f54346ffa7390f87281a68bf", "f19a6130bda24d2fae02a388802d8b63"]);
        assert!(extract_screen_ids("không có").is_empty());
    }
}
