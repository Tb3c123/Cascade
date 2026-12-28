//! Bóc ảnh base64 khỏi phản hồi Stitch, dùng chung cho `download_file` và `:download`.
use serde_json::Value;

/// MIME ảnh raster được phép phục vụ; SVG bị loại vì có thể chứa mã.
pub fn safe_mime(raw: &str) -> Option<&'static str> {
    let base = raw.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    ["image/png", "image/jpeg", "image/webp", "image/gif"].into_iter().find(|m| *m == base)
}

/// (mime, base64) từ một đối tượng JSON: dạng cũ `image[.data|.bytes]` hoặc dạng mới `dataString`.
pub fn image_from_json(j: &Value) -> Option<(String, String)> {
    let img = &j["image"];
    let data = [img, &img["data"], &img["bytes"], &img["dataString"], &j["dataString"]]
        .into_iter().find_map(Value::as_str)?;
    let mime = [&j["imageMetadata"], &j["image_metadata"], &img["imageMetadata"], &img["image_metadata"]]
        .into_iter().find_map(|m| m["mimeType"].as_str().or_else(|| m["mime_type"].as_str()))
        .unwrap_or("image/png");
    Some((mime.into(), data.into()))
}

/// Kết quả `download_file`: ảnh nằm trong `content[].data` hoặc trong JSON của `content[].text`.
pub fn image_of(result: &Value) -> Option<(String, String)> {
    result["content"].as_array()?.iter().find_map(|it| {
        if let Some(d) = it["data"].as_str() {
            return Some((it["mimeType"].as_str().unwrap_or("image/png").into(), d.into()));
        }
        image_from_json(&serde_json::from_str(it["text"].as_str()?).ok()?)
    })
}
