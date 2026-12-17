//! Danh sách artifact của workspace kèm giờ sửa và trạng thái của Plan, Report.
use crate::error::AppError;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{fs, path::Path, time::UNIX_EPOCH};

const KNOWN: [&str; 8] = ["DESIGN.md", "AGENTS.md", "memory/MEMORY.md", ".ai/PLAN.md", ".ai/REVIEW.md", ".ai/PLAN.html", ".ai/REPORT.html", ".state/runs/adhoc/checkpoint.md"];

/// Lúc bắt đầu của lượt chạy sớm nhất còn đang chạy trong workspace.
pub fn running_since(conn: &Connection, ws: Option<&str>) -> Result<Option<i64>, AppError> {
    conn.query_row(
        "SELECT MIN(m.created_at) FROM messages m JOIN threads t ON t.id = m.thread_id
         WHERE t.workspace_id = ?1 AND m.role = 'assistant' AND m.status IN ('pending','streaming')",
        params![ws], |r| r.get(0),
    ).map_err(|e| AppError::Internal(e.to_string()))
}

/// Plan, Report, Review: "writing" khi bị sửa trong lượt đang chạy, ngược lại "done". Tài liệu khác không có trạng thái.
fn status(path: &str, modified: Option<i64>, running_since: Option<i64>) -> Option<&'static str> {
    let work = path.starts_with(".ai/");
    if !work { return None; }
    match (modified, running_since) {
        (Some(m), Some(start)) if m >= start => Some("writing"),
        _ => Some("done"),
    }
}

fn modified_at(path: &Path) -> Option<i64> {
    let at = fs::metadata(path).ok()?.modified().ok()?;
    at.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs() as i64)
}

pub fn collect(data_dir: &Path, ws_dir: &Path, ws_id: Option<&str>, running_since: Option<i64>) -> Vec<Value> {
    let item = |rel: &str, kind: &str| {
        let modified = modified_at(&ws_dir.join(rel));
        json!({ "name": rel, "path": rel, "kind": kind, "modified_at": modified, "status": status(rel, modified, running_since) })
    };
    let mut items: Vec<Value> = KNOWN.iter().filter(|rel| ws_dir.join(rel).is_file())
        .map(|rel| item(rel, if *rel == "DESIGN.md" { "design" } else { "doc" })).collect();
    if let Some(id) = ws_id.filter(|s| !s.is_empty()) {
        let shared = data_dir.join("workspaces").join(id).join("context.md");
        if shared.is_file() {
            items.push(json!({ "name": "context.md (shared)", "path": "context.md", "kind": "context", "modified_at": modified_at(&shared) }));
        }
    }
    for (sub, kind) in [(".stitch", "design"), ("docs/design", "design"), (".ai/artifacts", "doc")] {
        let Ok(rd) = fs::read_dir(ws_dir.join(sub)) else { continue };
        for e in rd.flatten().take(12).filter(|e| e.path().is_file()) {
            items.push(item(&format!("{sub}/{}", e.file_name().to_string_lossy()), kind));
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::status;

    #[test]
    fn only_work_files_have_status() {
        assert_eq!(status("DESIGN.md", Some(10), Some(5)), None);
        assert_eq!(status(".ai/PLAN.html", Some(10), Some(5)), Some("writing"));
        assert_eq!(status(".ai/PLAN.html", Some(4), Some(5)), Some("done"));
        assert_eq!(status(".ai/PLAN.html", Some(10), None), Some("done"));
    }
}
