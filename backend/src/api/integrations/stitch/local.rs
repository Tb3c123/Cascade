use serde_json::{json, Value};
use std::{fs, path::Path, time::SystemTime};

const MAX_FILES: usize = 32;

/// Tệp thiết kế trong workspace, mới sửa nhất đứng trước, tối đa 32 tệp.
pub fn scan_local_designs(dir: &Path) -> Vec<Value> {
    let mut found = Vec::new();
    for sub in [".stitch", "docs/design"] {
        let Ok(rd) = fs::read_dir(dir.join(sub)) else { continue };
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_file() { continue; }
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let kind = match ext.as_str() {
                "html" | "htm" => "html",
                "png" | "jpg" | "jpeg" | "webp" | "svg" => "image",
                _ => continue,
            };
            let name = entry.file_name().to_string_lossy().to_string();
            let mtime = fs::metadata(&path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            found.push((mtime, format!("{sub}/{name}"), name, kind, path));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().take(MAX_FILES).map(|(_, rel, name, kind, path)| {
        let mut item = json!({ "id": rel, "title": name, "kind": kind, "path": rel });
        if kind == "html" { item["html"] = fs::read_to_string(&path).unwrap_or_default().into(); }
        item
    }).collect()
}
