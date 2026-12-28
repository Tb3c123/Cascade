//! Đọc hội thoại agy: tệp `.db` + `brain/`, tiêu đề từ `conversation_summaries.db` (chỉ đọc).

use super::{agy_home, preview, is_uuid, mtime, size_of, Conversation};
use crate::config::AppConfig;
use crate::workspace::discovery::WorkspaceInfo;
use crate::workspace::native_sessions::agy_workspace_id;
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::Path;

struct Summary { title: String, uris: String, busy: bool }

fn summaries(config: &AppConfig) -> Option<HashMap<String, Summary>> {
    let path = agy_home(config).join("conversation_summaries.db");
    let read = || -> rusqlite::Result<HashMap<String, Summary>> {
        let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut stmt = db.prepare("SELECT conversation_id, title, workspace_uris, status, not_fully_idle FROM conversation_summaries")?;
        let rows = stmt.query_map([], |r| {
            let status: String = r.get(3)?;
            let busy = r.get::<_, i64>(4).unwrap_or(0) != 0 || status.to_lowercase().contains("running");
            Ok((r.get::<_, String>(0)?, Summary { title: r.get(1)?, uris: r.get(2)?, busy }))
        })?;
        rows.collect()
    };
    read().ok()
}

pub fn scan_agy(config: &AppConfig, projects: &[WorkspaceInfo]) -> Vec<Conversation> {
    let home = agy_home(config);
    let meta = summaries(config);
    let Ok(rd) = fs::read_dir(home.join("conversations")) else { return Vec::new() };
    rd.flatten().filter_map(|e| {
        let file = e.path();
        let id = file.file_stem()?.to_str()?.to_string();
        if file.extension()? != "db" || !is_uuid(&id) {
            return None;
        }
        let paths = vec![file.clone(), file.with_extension("db-wal"), file.with_extension("db-shm"), home.join("brain").join(&id)];
        let info = meta.as_ref().and_then(|m| m.get(&id));
        let title = info.map(|s| s.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| id.clone());
        let project = info.and_then(|s| projects.iter()
            .filter(|p| s.uris.contains(&format!("{}\"", p.dir.display())) || s.uris.ends_with(&p.dir.display().to_string()))
            .max_by_key(|p| p.dir.as_os_str().len()).map(|p| p.id.clone()))
            .or_else(|| agy_workspace_id(&title, projects));
        let uris: Vec<String> = info.filter(|s| !s.uris.is_empty())
            .map(|s| serde_json::from_str(&s.uris).unwrap_or_else(|_| vec![s.uris.clone()])).unwrap_or_default();
        let tokens = tokens_of(&preview::transcript_path(config, &id));
        Some(Conversation {
            tokens,
            cwd: uris.first().map(|u| u.strip_prefix("file://").unwrap_or(u).to_string()), uris,
            cli: "agy".into(), project, modified_at: paths.iter().map(|p| mtime(p)).max().unwrap_or(0), bytes: paths.iter().map(|p| size_of(p)).sum(),
            lock: if meta.is_none() { Some("unknown") } else { info.is_some_and(|s| s.busy).then_some("running") }, title, native_id: id, paths, ..Conversation::default()
        })
    }).collect()
}

/// Ngữ cảnh ở lần gọi model gần nhất: phần mới cộng phần đọc từ cache của bước trả lời cuối.
pub fn context_of(path: &Path) -> Option<i64> {
    let file = File::open(path).ok()?;
    BufReader::new(file).split(b'\n').map_while(Result::ok)
        .filter_map(|l| serde_json::from_slice::<Value>(&l).ok())
        .filter(|v| v["type"] == "PLANNER_RESPONSE")
        .filter_map(|v| match (v["input_tokens"].as_i64(), v["cache_read_tokens"].as_i64()) {
            (None, None) => None,
            (new, cached) => Some(new.unwrap_or(0) + cached.unwrap_or(0)),
        })
        .filter(|n| *n > 0).last()
}

/// Token không tính cache đọc, cộng từ các bước trả lời trong bản ghi.
fn tokens_of(path: &Path) -> Option<i64> {
    let file = File::open(path).ok()?;
    BufReader::new(file).split(b'\n').map_while(Result::ok)
        .filter_map(|l| serde_json::from_slice::<Value>(&l).ok())
        .filter_map(|v| Some(v["input_tokens"].as_i64()? + v["output_tokens"].as_i64().unwrap_or(0)))
        .reduce(|a, b| a + b)
}
