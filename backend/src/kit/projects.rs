//! Luật 3-CLI trong từng dự án (`.agents/`, `.claude/`, `.codex/`, `.mcp.json`) là bản sinh từ kit.
//! Kit tự mang tool `tools/project_loader/cli_bridge.py`: Cascade chỉ gọi nó để xem lệch và đồng bộ.

use crate::config::AppConfig;
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::Mutex;

/// Đường dẫn tool trong kit; kit mẫu không có tool này thì trang chỉ báo "chưa hỗ trợ".
pub const BRIDGE: &str = "tools/project_loader/cli_bridge.py";

static SYNC: Mutex<()> = Mutex::const_new(());

#[derive(Debug, Serialize, PartialEq)]
pub struct ProjectDrift { pub name: String, pub dir: String, pub changed: Vec<String> }

#[derive(Debug, Serialize)]
pub struct ProjectsReport { pub available: bool, pub projects: Vec<ProjectDrift> }

#[derive(Deserialize)]
struct Row { project_dir: String, #[serde(default)] changed: Vec<String> }

pub fn bridge_path(config: &AppConfig) -> PathBuf { config.shared_dir.join(BRIDGE) }

/// Tên hiển thị: đường dẫn tính từ gốc workspace (vd `cascade/app`), không thì tên thư mục.
fn display_name(root: &Path, dir: &str) -> String {
    let p = Path::new(dir);
    match p.strip_prefix(root) {
        Ok(rel) if !rel.as_os_str().is_empty() => rel.to_string_lossy().into_owned(),
        _ => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| dir.to_string()),
    }
}

/// Đọc kết quả JSON của tool; bỏ qua dòng in lẫn phía trước nếu có.
pub fn parse_report(root: &Path, stdout: &str) -> Result<Vec<ProjectDrift>, String> {
    // Dòng in lẫn có thể cũng mở đầu bằng `[` (vd `[OK] ...`): thử từng dòng, lấy chỗ đầu tiên đọc được.
    let starts = stdout.match_indices('\n').map(|(i, _)| i + 1).chain([0]).filter(|&i| stdout[i..].starts_with('['));
    let mut starts: Vec<usize> = starts.collect();
    starts.sort_unstable();
    let rows: Vec<Row> = starts.iter().find_map(|&i| serde_json::from_str(&stdout[i..]).ok())
        .ok_or("Không đọc được danh sách dự án từ tool đồng bộ.")?;
    Ok(rows.into_iter().map(|r| ProjectDrift { name: display_name(root, &r.project_dir), dir: r.project_dir, changed: r.changed }).collect())
}

/// `write = false`: chỉ liệt kê tệp lệch. `write = true`: ghi lại các tệp sinh từ kit cho mọi dự án.
pub async fn projects(config: &AppConfig, write: bool) -> Result<ProjectsReport, AppError> {
    let script = bridge_path(config);
    if !script.is_file() {
        return Ok(ProjectsReport { available: false, projects: vec![] });
    }
    let _guard = SYNC.lock().await;
    let root = std::fs::canonicalize(&config.workspace_root).unwrap_or_else(|_| config.workspace_root.clone());
    let mut cmd = Command::new(std::env::var("CASCADE_PYTHON").unwrap_or_else(|_| "python3".into()));
    cmd.arg(&script).arg("--sync-all").arg(&root);
    if !write {
        cmd.arg("--check");
    }
    // Không để tool đẻ __pycache__ trong kit: sẽ hiện thành "tệp đang sửa" trên trang này.
    cmd.env("PYTHONDONTWRITEBYTECODE", "1").stdin(Stdio::null()).kill_on_drop(true);
    let out = tokio::time::timeout(Duration::from_secs(120), cmd.output()).await
        .map_err(|_| AppError::Conflict("Tool đồng bộ dự án chạy quá 120 giây.".into()))?
        .map_err(|e| AppError::Conflict(format!("Không chạy được tool đồng bộ dự án: {e}")))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("không rõ lỗi");
        return Err(AppError::Conflict(format!("Tool đồng bộ dự án lỗi: {}", last.chars().take(300).collect::<String>())));
    }
    let projects = parse_report(&root, &String::from_utf8_lossy(&out.stdout)).map_err(AppError::Conflict)?;
    Ok(ProjectsReport { available: true, projects })
}
