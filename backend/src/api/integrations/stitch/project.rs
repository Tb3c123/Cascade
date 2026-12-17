//! Chuẩn hóa ID dự án Stitch và lấy màn hình dự phòng khi dự án chưa có màn hình nào.
use super::{call_stitch_mcp, StitchLink};
use crate::config::AppConfig;
use serde_json::{json, Value};
use std::{fs, io, path::PathBuf};

/// Tệp riêng của một workspace trong thư mục dữ liệu; từ chối ID có thể thoát ra ngoài.
pub fn ws_file(config: &AppConfig, ws: Option<&str>, name: &str) -> Option<PathBuf> {
    let ws = ws.filter(|w| !w.is_empty() && !w.contains('/') && !w.contains(".."))?;
    Some(config.data_dir.join("workspaces").join(ws).join(name))
}

pub fn save_link(config: &AppConfig, ws: &str, link: &StitchLink) -> io::Result<()> {
    let path = ws_file(config, Some(ws), "stitch.json").ok_or_else(|| io::Error::other("workspace_id không hợp lệ"))?;
    if let Some(dir) = path.parent() { fs::create_dir_all(dir)?; }
    fs::write(path, serde_json::to_string(link)?)
}

/// Chấp nhận `123`, `projects/123` hoặc cả đường dẫn có `/projects/123?x=1`; trả về đúng ID.
pub fn normalize_id(raw: &str) -> String {
    let t = raw.trim();
    let tail = t.rsplit_once("projects/").map_or(t, |(_, rest)| rest);
    tail.split(|c: char| c == '/' || c == '?' || c == '#' || c.is_whitespace()).next().unwrap_or("").to_string()
}

/// `list_screens` trả mảng hoặc `{ "screens": [...] }`; dự án trống trả `{}`.
pub fn screens_of(v: &Value) -> Vec<Value> {
    v.as_array().or_else(|| v.get("screens").and_then(Value::as_array)).cloned().unwrap_or_default()
}

/// Dự án mới sinh chưa có màn hình thì dùng ảnh đại diện của chính dự án.
pub async fn thumbnail_screens(key: &str, id: &str) -> Value {
    let Ok(p) = call_stitch_mcp(key, "get_project", json!({ "name": format!("projects/{id}") })).await else { return json!([]) };
    let shot = &p["thumbnailScreenshot"];
    if shot["downloadUrl"].as_str().is_none() { return json!([]); }
    json!([{ "name": format!("projects/{id}"), "title": p["title"], "screenshot": shot }])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_prefix_and_url_noise() {
        assert_eq!(normalize_id("projects/5746122253632643544"), "5746122253632643544");
        assert_eq!(normalize_id(" https://stitch.withgoogle.com/projects/5746122253632643544?pli=1 "), "5746122253632643544");
        assert_eq!(normalize_id("5746122253632643544"), "5746122253632643544");
    }

    #[test]
    fn empty_project_has_no_screens() {
        assert!(screens_of(&json!({})).is_empty());
        assert_eq!(screens_of(&json!({ "screens": [{ "name": "a" }] })).len(), 1);
        assert_eq!(screens_of(&json!([1, 2])).len(), 2);
    }
}
