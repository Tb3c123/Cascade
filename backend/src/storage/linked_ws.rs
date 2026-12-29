//! Lưu trữ các thư mục Project liên kết ngoài `CASCADE_WORKSPACE_ROOT`.

use crate::error::AppError;
use rusqlite::{params, Connection};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct LinkedWorkspace {
    pub id: String,
    pub name: String,
    pub dir: PathBuf,
    pub created_at: i64,
    /// Repo do Cascade clone: không tin `project.yaml` của nó.
    pub ignore_manifest: bool,
}

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS linked_workspaces (
          id TEXT PRIMARY KEY,
          name TEXT NOT NULL,
          dir TEXT NOT NULL UNIQUE,
          created_at INTEGER NOT NULL
        );",
    )
    .map_err(|e| AppError::Internal(format!("init linked_workspaces: {e}")))?;
    // Lỗi = cột đã có.
    let _ = conn.execute("ALTER TABLE linked_workspaces ADD COLUMN ignore_manifest INTEGER NOT NULL DEFAULT 0", []);
    Ok(())
}

pub fn list(conn: &Connection) -> Result<Vec<LinkedWorkspace>, AppError> {
    let mut stmt = conn
        .prepare("SELECT id, name, dir, created_at, ignore_manifest FROM linked_workspaces ORDER BY LOWER(name) ASC")
        .map_err(|e| AppError::Internal(format!("prepare list linked_workspaces: {e}")))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(LinkedWorkspace {
                id: r.get(0)?,
                name: r.get(1)?,
                dir: PathBuf::from(r.get::<_, String>(2)?),
                created_at: r.get(3)?,
                ignore_manifest: r.get(4)?,
            })
        })
        .map_err(|e| AppError::Internal(format!("query linked_workspaces: {e}")))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| AppError::Internal(format!("collect linked_workspaces: {e}")))
}

pub fn insert(conn: &Connection, id: &str, name: &str, dir: &str, now: i64) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO linked_workspaces (id, name, dir, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![id, name, dir, now],
    )
    .map_err(|e| AppError::Conflict(format!("Thư mục đã được liên kết hoặc trùng mã: {e}")))?;
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> Result<bool, AppError> {
    let n = conn
        .execute("DELETE FROM linked_workspaces WHERE LOWER(id) = LOWER(?1)", params![id])
        .map_err(|e| AppError::Internal(format!("delete linked_workspaces: {e}")))?;
    Ok(n > 0)
}

pub fn slugify_id(raw: &str) -> String {
    let s: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    let trimmed = s.trim_matches('-').to_string();
    if trimmed.is_empty() || trimmed == "__root__" { "project".into() } else { trimmed }
}

pub fn scaffold_project_dir(dir: &Path, id: &str, name: &str) -> Result<(), AppError> {
    fs::create_dir_all(dir.join("memory"))
        .map_err(|e| AppError::Internal(format!("tạo thư mục project: {e}")))?;
    let yaml = format!("project:\n  id: {id}\n  name: \"{name}\"\n  constraints:\n    max_lines_per_file: 150\n");
    let agents = format!(
        "# {name}\n\n- Quy trình & chuẩn dùng chung: `../shared/templates/DEV_TEAM_RULES.md`\n\
         - Danh mục kỹ năng: `../shared/dev_skills/CATALOG.md`\n- Bộ nhớ dự án: `./memory/MEMORY.md`\n"
    );
    let ptr = "Tuân thủ đầy đủ quy định dự án tại `AGENTS.md`.\n";
    let mem = format!("# {name} — Memory\n");
    for (rel, body) in [
        ("project.yaml", yaml.as_str()), ("AGENTS.md", agents.as_str()),
        ("CLAUDE.md", ptr), ("GEMINI.md", ptr), ("memory/MEMORY.md", mem.as_str()),
    ] {
        fs::write(dir.join(rel), body).map_err(|e| AppError::Internal(format!("ghi {rel}: {e}")))?;
    }
    Ok(())
}

pub fn sanitize_name(raw: &str) -> Result<(String, String), AppError> {
    let name = raw.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(AppError::BadRequest("Tên project phải từ 1 đến 64 ký tự.".into()));
    }
    if name.starts_with('.') || name.eq_ignore_ascii_case("shared") || name.contains("..")
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
    {
        return Err(AppError::BadRequest("Tên project chỉ được chứa chữ, số, khoảng trắng, '-', '_'.".into()));
    }
    let id = name.to_lowercase().replace(' ', "-");
    if id == "__root__" { return Err(AppError::BadRequest("Tên project không hợp lệ.".into())); }
    Ok((name.to_string(), id))
}

pub fn upsert(conn: &Connection, id: &str, name: &str, dir: &str, now: i64) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO linked_workspaces (id, name, dir, created_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, dir = excluded.dir",
        params![id, name, dir, now],
    )
    .map_err(|e| AppError::Conflict(format!("Không thể gắn thư mục: {e}")))?;
    Ok(())
}

pub fn list_dirs(raw_path: Option<&str>, fallback: &Path) -> Result<serde_json::Value, AppError> {
    let target = raw_path.map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| fallback.to_path_buf());
    let canon = fs::canonicalize(&target).map_err(|_| AppError::BadRequest("Thư mục không tồn tại hoặc không truy cập được.".into()))?;
    if !canon.is_dir() { return Err(AppError::BadRequest("Đường dẫn phải là một thư mục.".into())); }
    let parent = canon.parent().map(|p| p.to_string_lossy().into_owned());
    let mut dirs: Vec<serde_json::Value> = fs::read_dir(&canon).map_err(|e| AppError::BadRequest(format!("Không đọc được thư mục: {e}")))?
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_dir() { return None; }
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with('.') { return None; }
            Some(serde_json::json!({ "name": n, "path": p.to_string_lossy() }))
        })
        .collect();
    dirs.sort_by(|a, b| a["name"].as_str().unwrap_or("").to_lowercase().cmp(&b["name"].as_str().unwrap_or("").to_lowercase()));
    dirs.truncate(200);
    Ok(serde_json::json!({ "current": canon.to_string_lossy(), "parent": parent, "dirs": dirs }))
}

pub fn cleanup_empty_claude_dir(claude_home: &Path, project_dir: &Path) {
    let encoded = project_dir.to_string_lossy().replace(['/', '\\'], "-");
    let dir = claude_home.join("projects").join(encoded);
    if !dir.is_dir() { return; }
    let has_jsonl = fs::read_dir(&dir).into_iter().flatten().flatten()
        .any(|e| e.path().extension().and_then(|x| x.to_str()) == Some("jsonl"));
    if !has_jsonl { let _ = fs::remove_dir_all(&dir); }
}
