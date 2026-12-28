//! Gộp 3 CLI với dữ liệu Cascade: liên kết luồng, sổ phiên và khoá xoá.

use super::{agy, scan, Conversation};
use crate::auth::unix_now;
use crate::config::AppConfig;
use crate::db::{ledger_repo, Db};
use crate::error::AppError;
use crate::workspace::discovery;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

const RECENT_SECS: i64 = 600;

pub async fn collect(db: &Db, config: &AppConfig) -> Result<Vec<Conversation>, AppError> {
    let links = db.run(ledger_repo::links).await?;
    let ledger = db.run(ledger_repo::known).await?;
    let cfg = config.clone();
    let mut items = tokio::task::spawn_blocking(move || scan_all(&cfg)).await
        .map_err(|e| AppError::Internal(format!("scan storage: {e}")))?;
    let now = unix_now();
    for c in &mut items {
        let key = (c.cli.clone(), c.native_id.clone());
        c.from_cascade = ledger.contains(&key);
        if let Some(link) = links.get(&key) {
            c.thread_id = Some(link.thread_id.clone());
            c.thread_title = Some(link.title.clone());
            if link.running {
                c.lock = Some("running");
            }
        }
        // Phiên Lead ngoài Cascade được ghim; phiên mồ côi do Cascade tạo thì không, để dọn được.
        let orphan = c.from_cascade && c.thread_id.is_none();
        if c.lock.is_none() && !orphan && c.title.contains('[') && c.title.contains("] Lead") {
            c.lock = Some("pinned");
        }
        if c.lock.is_none() && now - c.modified_at < RECENT_SECS {
            c.lock = Some("recent");
        }
        // agy không đặt tên cho phiên chạy -p: hiện tên thread (sau luật ghim, để không ghim nhầm).
        if let Some(name) = c.thread_title.as_ref().filter(|_| c.title == c.native_id) {
            c.title = name.clone();
        }
    }
    items.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    Ok(items)
}

pub(crate) fn scan_all(config: &AppConfig) -> Vec<Conversation> {
    let projects = discovery::discover_projects(&config.workspace_root).unwrap_or_default();
    let mut items = agy::scan_agy(config, &projects);
    items.extend(scan::scan_claude(config, &projects));
    items.extend(scan::scan_codex(config, &projects));
    // Phiên worker đã ghim chỉ xoá khi mở khoá từng mục.
    let pinned: String = projects.iter().map(|p| p.dir.clone()).chain([config.workspace_root.clone()])
        .filter_map(|d| fs::read_to_string(d.join(".state/runs/worker_sessions.json")).ok()).collect();
    let live = live_claude(&config.claude_home);
    for c in &mut items {
        if c.cli == "claude" && live.as_ref().is_none_or(|l| l.contains(&c.native_id)) {
            c.lock = Some(if live.is_some() { "running" } else { "unknown" });
        } else if c.lock.is_none() && pinned.contains(&c.native_id) {
            c.lock = Some("pinned");
        }
    }
    items
}

/// Còn tệp nào mang mã phiên trên đĩa không; thư mục không đọc được là lỗi, không coi như đã xoá.
pub(crate) fn on_disk(config: &AppConfig, cli: &str, id: &str) -> std::io::Result<bool> {
    fn find(dir: &Path, depth: usize, id: &str) -> std::io::Result<bool> {
        let rd = match fs::read_dir(dir) {
            Ok(rd) => rd,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e),
        };
        for entry in rd {
            let entry = entry?;
            if entry.file_name().to_string_lossy().contains(id)
                || (depth > 0 && entry.file_type()?.is_dir() && find(&entry.path(), depth - 1, id)?) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    let claude = &config.claude_home;
    let roots = match cli {
        "agy" => vec![(super::agy_home(config).join("conversations"), 0), (super::agy_home(config).join("brain"), 0)],
        "claude" => vec![(claude.join("projects"), 1), (claude.join("file-history"), 0), (claude.join("session-env"), 0)],
        _ => vec![(config.codex_home.join("sessions"), 4)],
    };
    roots.iter().try_fold(false, |hit, (dir, depth)| Ok(find(dir, *depth, id)? || hit))
}

/// Nội dung tệp `sessions/<pid>.json` của tiến trình claude còn sống; `None` = không đọc được.
fn live_claude(home: &Path) -> Option<String> {
    let rd = match fs::read_dir(home.join("sessions")) {
        Ok(rd) => rd,
        Err(e) => return (e.kind() == ErrorKind::NotFound).then(String::new),
    };
    let mut out = String::new();
    for entry in rd {
        let p = entry.ok()?.path();
        let alive = p.extension().is_some_and(|x| x == "json")
            && p.file_stem().and_then(|s| s.to_str()).is_some_and(|pid| Path::new("/proc").join(pid).exists());
        if alive {
            out.push_str(&fs::read_to_string(p).ok()?);
        }
    }
    Some(out)
}
