//! Tự gắn Stitch Project khi agent đã nhắc tới link/ID dự án Stitch trong chat của workspace.
use super::{call_stitch_mcp, StitchLink};
use crate::error::AppError;
use crate::state::AppState;
use rusqlite::params;
use serde_json::{json, Value};
use std::fs;

/// Lấy ID số của dự án Stitch đầu tiên trong `text`: `.../projects/<ID>` (ID từ 10 chữ số).
pub fn extract_project_id(text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(at) = rest.find("projects/") {
        rest = &rest[at + "projects/".len()..];
        let id: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if id.len() >= 10 {
            return Some(id);
        }
    }
    None
}

/// Các ID Stitch trong tin gần nhất của workspace, mới nhất trước.
pub fn recent_ids(conn: &rusqlite::Connection, ws_id: &str) -> Result<Vec<String>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT m.content FROM messages m JOIN threads t ON t.id = m.thread_id
             WHERE t.workspace_id = ?1 AND m.content LIKE '%stitch%' AND m.content LIKE '%projects/%'
             ORDER BY m.created_at DESC LIMIT 30",
        )
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let rows = stmt
        .query_map(params![ws_id], |r| r.get::<_, String>(0))
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let mut out: Vec<String> = Vec::new();
    for text in rows.flatten() {
        if let Some(id) = extract_project_id(&text) {
            if !out.contains(&id) {
                out.push(id);
            }
        }
    }
    Ok(out)
}

/// Thử từng ID tìm được; ID đầu tiên Stitch trả được màn hình thì lưu thành liên kết của workspace.
pub async fn try_autolink(st: &AppState, ws: Option<&str>, key: &str) -> Option<(StitchLink, Value)> {
    let ws = ws.filter(|w| !w.is_empty() && !w.contains('/') && !w.contains(".."))?.to_string();
    let ids = st.db.run({ let ws = ws.clone(); move |c| recent_ids(c, &ws) }).await.ok()?;
    for id in ids {
        let Ok(screens) = call_stitch_mcp(key, "list_screens", json!({ "projectId": id })).await else { continue };
        let dir = st.config.data_dir.join("workspaces").join(&ws);
        let link = StitchLink { stitch_project_id: id.clone(), stitch_url: format!("https://stitch.withgoogle.com/projects/{id}"), ..Default::default() };
        fs::create_dir_all(&dir).ok()?;
        fs::write(dir.join("stitch.json"), serde_json::to_string(&link).ok()?).ok()?;
        return Some((link, screens));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::extract_project_id;

    #[test]
    fn finds_id_in_url_and_ignores_short_numbers() {
        assert_eq!(extract_project_id("xem https://stitch.withgoogle.com/projects/11140911082059492596?x=1").as_deref(), Some("11140911082059492596"));
        assert_eq!(extract_project_id("src/projects/12 và projects/11140911082059492596").as_deref(), Some("11140911082059492596"));
        assert_eq!(extract_project_id("không có gì"), None);
    }
}
