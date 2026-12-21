//! Tìm hoặc tạo project của `agy` theo thư mục workspace, để hội thoại mới vào đúng project
//! thay vì rơi vào `default-cli-project` (thư mục cha của mọi workspace).
use crate::auth::random_bytes;
use crate::config::AppConfig;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static CREATE_LOCK: Mutex<()> = Mutex::new(());
const DEFAULT_ID: &str = "default-cli-project";

pub fn projects_dir(config: &AppConfig) -> PathBuf {
    config.claude_home.parent().unwrap_or(Path::new("/root")).join(".gemini/config/projects")
}

fn norm_uri(uri: &str) -> String {
    uri.trim_end_matches('/').to_string()
}

/// Chuẩn hóa đường dẫn thành RFC 8089 `file://` URI (hỗ trợ cả Windows `\\?\D:\...`).
pub fn path_to_file_uri_str(raw: &str) -> String {
    let s = raw.strip_prefix(r"\\?\").unwrap_or(raw).replace('\\', "/");
    let trimmed = s.trim_end_matches('/');
    if trimmed.starts_with('/') { format!("file://{trimmed}") } else { format!("file:///{trimmed}") }
}

fn path_to_file_uri(path: &Path) -> String {
    path_to_file_uri_str(&path.to_string_lossy())
}

fn project_uris(v: &Value) -> Vec<String> {
    let list = v.pointer("/projectResources/resources").and_then(Value::as_array);
    list.into_iter().flatten().filter_map(|r| {
        r.get("folderUri").or_else(|| r.pointer("/gitFolder/folderUri")).and_then(Value::as_str).map(norm_uri)
    }).collect()
}

fn uuid_v4() -> Option<String> {
    let mut b = random_bytes::<16>().ok()?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = hex::encode(b);
    Some(format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]))
}

/// Trả id project của `cwd`; chưa có thì tạo tệp mới. Mọi lỗi đều trả `None` để phiên chat vẫn chạy.
pub fn resolve_in(dir: &Path, cwd: &Path) -> Option<String> {
    let cwd = fs::canonicalize(cwd).ok().filter(|p| p.is_dir())?;
    let uri = path_to_file_uri(&cwd);
    let _guard = CREATE_LOCK.lock().ok()?;
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") { continue; }
        let Some(v) = fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { continue };
        let id = v.get("id").and_then(Value::as_str).unwrap_or_default();
        if id.is_empty() || id == DEFAULT_ID { continue; }
        if project_uris(&v).contains(&uri) { return Some(id.to_string()); }
    }
    let id = uuid_v4()?;
    let name = cwd.file_name()?.to_string_lossy().into_owned();
    let body = json!({ "id": id, "name": name, "projectResources": { "resources": [{ "folderUri": uri }] },
        "settings": {}, "isWorkspaceOnly": false });
    fs::create_dir_all(dir).ok()?;
    fs::write(dir.join(format!("{id}.json")), serde_json::to_string_pretty(&body).ok()?).ok()?;
    Some(id)
}

/// Chỉ dùng cho phiên mới của một workspace; chat tự do hoặc thư mục gốc giữ project mặc định.
pub fn resolve_or_create(config: &AppConfig, cwd: &Path, workspace_id: Option<&str>) -> Option<String> {
    workspace_id.filter(|w| !w.is_empty())?;
    if fs::canonicalize(cwd).ok() == fs::canonicalize(&config.workspace_root).ok() { return None; }
    resolve_in(&projects_dir(config), cwd)
}

/// Xoá tệp project JSON của `agy` ứng với `cwd` (bỏ qua `default-cli-project`).
pub fn remove_in(dir: &Path, cwd: &Path) -> bool {
    let Ok(real) = fs::canonicalize(cwd) else { return false };
    let uri = path_to_file_uri(&real);
    let Ok(_guard) = CREATE_LOCK.lock() else { return false };
    let mut removed = false;
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") { continue; }
        let Some(v) = fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { continue };
        let id = v.get("id").and_then(Value::as_str).unwrap_or_default();
        if id.is_empty() || id == DEFAULT_ID { continue; }
        if project_uris(&v).contains(&uri) && fs::remove_file(&path).is_ok() {
            removed = true;
        }
    }
    removed
}

pub fn remove_project(config: &AppConfig, cwd: &Path) -> bool {
    remove_in(&projects_dir(config), cwd)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cascade_agyp_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn matches_existing_and_creates_once() {
        let root = tmp("a");
        let (dir, ws) = (root.join("projects"), root.join("ws"));
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(&ws).unwrap();
        let real = fs::canonicalize(&ws).unwrap();
        let put = |name: &str, body: Value| fs::write(dir.join(name), body.to_string()).unwrap();
        put("default-cli-project.json", json!({"id":DEFAULT_ID,"projectResources":{"resources":[{"folderUri":format!("file://{}", real.display())}]}}));
        let created = resolve_in(&dir, &ws).unwrap();
        assert_ne!(created, DEFAULT_ID);
        assert_eq!(resolve_in(&dir, &ws).as_deref(), Some(created.as_str()), "gọi lại phải trùng id");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        let git = tmp("b");
        let g = fs::canonicalize(&git).unwrap();
        put("x.json", json!({"id":"git-1","projectResources":{"resources":[{"gitFolder":{"folderUri":format!("file://{}/", g.display())}}]}}));
        assert_eq!(resolve_in(&dir, &git).as_deref(), Some("git-1"));
    }

    #[test]
    fn unwritable_dir_or_missing_cwd_is_none() {
        assert!(resolve_in(&tmp("c").join("p"), &PathBuf::from("/không/có/thư/mục")).is_none());
    }

    #[test]
    fn file_uri_handles_unix_and_windows_paths() {
        assert_eq!(path_to_file_uri_str("/mnt/disk1/app/"), "file:///mnt/disk1/app");
        assert_eq!(path_to_file_uri_str(r"\\?\D:\Projects\my-app\"), "file:///D:/Projects/my-app");
        assert_eq!(path_to_file_uri_str(r"C:\Users\dev\repo"), "file:///C:/Users/dev/repo");
    }
}
