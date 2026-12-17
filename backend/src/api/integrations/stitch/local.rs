use serde_json::{json, Value};
use std::{fs, path::Path};

pub fn scan_local_designs(dir: &Path) -> Vec<Value> {
    let mut out = Vec::new();
    for sub in [".stitch", "docs/design"] {
        let p = dir.join(sub);
        let Ok(rd) = fs::read_dir(&p) else { continue };
        for entry in rd.flatten().take(32) {
            let path = entry.path();
            if !path.is_file() { continue; }
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let rel = format!("{sub}/{}", entry.file_name().to_string_lossy());
            let name = entry.file_name().to_string_lossy().to_string();
            if ext == "html" || ext == "htm" {
                let html = fs::read_to_string(&path).unwrap_or_default();
                out.push(json!({ "id": rel, "title": name, "kind": "html", "path": rel, "html": html }));
            } else if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "svg") {
                out.push(json!({ "id": rel, "title": name, "kind": "image", "path": rel }));
            }
        }
    }
    out
}
