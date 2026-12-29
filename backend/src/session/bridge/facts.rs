//! Dữ liệu cầu nối đọc từ DB, `handoff_note.md` và git. Thiếu phần nào thì bỏ phần đó, không chặn lượt chat.
use crate::config::AppConfig;
use crate::db::thread_repo::ThreadRow;
use crate::error::AppError;
use crate::history::{db_err, open_ro, segments};
use crate::session::visible::visible;
use rusqlite::{params, Connection};
use std::{fs, path::Path, process::Command, time::UNIX_EPOCH};

const MAX_SEGMENTS: usize = 5;

#[derive(Default)]
pub struct Facts {
    /// Yêu cầu đầu tiên của người dùng, khi nó không nằm sẵn trong các lượt được chép.
    pub origin: Option<String>,
    pub segments: usize,
    pub outline: Vec<String>,
    pub attachments: Vec<String>,
    pub note: Option<String>,
    pub commits: Option<String>,
    segment_started: Option<i64>,
}

impl Facts {
    /// `first..=last`: khoảng `seq` của các lượt được chép vào cầu nối.
    pub fn load(thread: &ThreadRow, config: &AppConfig, first: i64, last: i64) -> Self {
        let read = open_ro(&config.db_path).and_then(|conn| from_db(&conn, &thread.id, config, first, last));
        let mut facts = read.unwrap_or_else(|e| {
            tracing::warn!("Cầu nối thiếu dữ liệu lịch sử của {}: {e}", thread.id);
            Self::default()
        });
        let path = config.data_dir.join("runs").join(&thread.id).join("handoff_note.md");
        facts.note = note_since(&path, facts.segment_started.unwrap_or(thread.created_at));
        facts.commits = recent_commits(thread.workspace_path.as_deref());
        facts
    }
}

fn from_db(conn: &Connection, thread_id: &str, config: &AppConfig, first: i64, last: i64) -> Result<Facts, AppError> {
    let outline = segments::outline(conn, thread_id, MAX_SEGMENTS)?;
    let mut stmt = conn.prepare("SELECT content FROM messages WHERE thread_id = ?1 AND role = 'user' AND seq < ?2 ORDER BY seq LIMIT 20")
        .map_err(db_err)?;
    let asks = stmt.query_map(params![thread_id, first], |r| r.get::<_, String>(0)).map_err(db_err)?
        .collect::<Result<Vec<_>, _>>().map_err(db_err)?;
    let origin = asks.iter().find(|c| !segments::is_noise(c)).or(asks.first()).map(|c| visible(c)).filter(|c| !c.is_empty());
    let mut stmt = conn.prepare(
        "SELECT filename, media_type, storage_key FROM attachments WHERE thread_id = ?1 AND message_seq BETWEEN ?2 AND ?3
         ORDER BY message_seq DESC, created_at DESC LIMIT 10",
    ).map_err(db_err)?;
    let dir = config.attachments_dir();
    let attachments = stmt.query_map(params![thread_id, first, last], |r| {
        let (name, kind, key): (String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
        Ok(format!("- {name} ({kind}): {}", dir.join(key).display()))
    }).map_err(db_err)?.collect::<Result<Vec<_>, _>>().map_err(db_err)?;
    Ok(Facts { origin, segments: outline.total, outline: outline.lines, attachments, segment_started: outline.started_at, ..Facts::default() })
}

/// Ghi chú viết trước đầu chặng đã cũ so với những gì chat đang làm.
fn note_since(path: &Path, since: i64) -> Option<String> {
    let modified = fs::metadata(path).and_then(|m| m.modified()).ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    let text = fs::read_to_string(path).ok().filter(|_| modified >= since)?;
    (!text.trim().is_empty()).then(|| text.trim().to_string())
}

fn recent_commits(cwd: Option<&str>) -> Option<String> {
    let dir = cwd.map(Path::new).filter(|p| p.join(".git").exists())?;
    let out = Command::new("git").arg("-C").arg(dir).args(["log", "-3", "--format=%h %s"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !text.is_empty()).then(|| format!("3 commit gần nhất:\n{text}\n"))
}
