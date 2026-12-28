//! Guard OracleAgent: chặn mọi đường xóa dữ liệu thuộc OracleAgent; không xác minh được thì từ chối.
//! Chỉ đọc siêu dữ liệu và tin người dùng đầu tiên, không quét toàn văn (tránh giữ nhầm phiên Cascade).

use super::{inventory, linked_ws, Conversation};
use crate::config::AppConfig;
use crate::db::{ledger_repo, thread_repo};
use crate::error::AppError;
use crate::workspace::discovery;
use rusqlite::{Connection, Params};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

type Guard = Result<(), AppError>;
/// Kết quả quét 3 CLI, chỉ quét khi cần và dùng chung giữa các thread.
type Cache = Option<Vec<Conversation>>;

fn deny() -> AppError { AppError::Conflict("protected_oracle: Không thể xóa dữ liệu thuộc OracleAgent.".into()) }
fn unsure() -> AppError { AppError::Conflict("protected_oracle: Không xác minh được dữ liệu, từ chối xóa.".into()) }
fn db_err(e: rusqlite::Error) -> AppError { AppError::Internal(format!("protect: {e}")) }

pub fn is_oracle_text(s: &str) -> bool { s.to_lowercase().contains("oracle") }

/// Cả đường dẫn gốc lẫn đường dẫn thật; phần chưa tồn tại thì xét tổ tiên gần nhất. `None` = không rõ.
fn probe(p: &Path) -> Option<bool> {
    let hit = |x: &Path| is_oracle_text(&x.to_string_lossy());
    if hit(p) || fs::read_link(p).is_ok_and(|t| hit(&t)) { return Some(true); }
    for a in p.ancestors().take_while(|a| !a.as_os_str().is_empty()) {
        match fs::canonicalize(a) {
            Ok(real) => return Some(hit(&real)),
            Err(e) if e.kind() == ErrorKind::NotFound || e.raw_os_error() == Some(libc::ENOTDIR) => {}
            Err(_) => return None,
        }
    }
    Some(false)
}

/// `true` cả khi không xác minh được.
pub fn is_oracle_path(p: &Path) -> bool { probe(p) != Some(false) }

fn text(s: &str) -> Guard { if is_oracle_text(s) { Err(deny()) } else { Ok(()) } }
fn path(p: &Path) -> Guard { probe(p).ok_or_else(unsure).and_then(|hit| if hit { Err(deny()) } else { Ok(()) }) }

/// `file://` URI (có mã `%xx`) hoặc đường dẫn thường.
fn local(raw: &str) -> String {
    let mut parts = raw.strip_prefix("file://").unwrap_or(raw).split('%');
    let mut out = parts.next().unwrap_or("").as_bytes().to_vec();
    for part in parts {
        match part.get(..2).and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(b) => { out.push(b); out.extend_from_slice(&part.as_bytes()[2..]); }
            None => { out.push(b'%'); out.extend_from_slice(part.as_bytes()); }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn check_conversation(conv: &Conversation, linked_title: Option<&str>, linked_ws: Option<&str>) -> Guard {
    [Some(conv.title.as_str()), conv.project.as_deref(), linked_title, linked_ws].into_iter().flatten().try_for_each(text)?;
    for raw in conv.cwd.iter().chain(&conv.uris) {
        let real = local(raw);
        text(&real)?;
        if Path::new(&real).is_absolute() { path(Path::new(&real))?; }
    }
    conv.paths.iter().try_for_each(|p| path(p))?;
    // agy không đọc được DB tóm tắt, hoặc claude/codex không mở được bản ghi: thiếu siêu dữ liệu.
    let blind = match conv.cli.as_str() {
        "agy" => conv.lock == Some("unknown"),
        _ => conv.paths.first().is_some_and(|p| fs::File::open(p).is_err()),
    };
    if blind { Err(unsure()) } else { Ok(()) }
}

pub fn check_worktree(dir: &Path, branch: Option<&str>) -> Guard {
    path(dir)?;
    branch.map_or(Ok(()), text)
}

fn column(conn: &Connection, sql: &str, args: impl Params) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(sql).map_err(db_err)?;
    let rows = stmt.query_map(args, |r| r.get(0)).map_err(db_err)?;
    rows.collect::<Result<_, _>>().map_err(db_err)
}

/// Mã, tên và thư mục của project, kể cả project liên kết.
fn check_project(conn: &Connection, cfg: &AppConfig, ws_id: &str) -> Guard {
    text(ws_id)?;
    let linked = linked_ws::list(conn)?;
    let found = discovery::discover_with_linked(&cfg.workspace_root, &linked)?;
    let known = found.iter().map(|p| (&p.id, &p.name, &p.dir)).chain(linked.iter().map(|l| (&l.id, &l.name, &l.dir)));
    for (_, name, dir) in known.filter(|(id, ..)| id.eq_ignore_ascii_case(ws_id) && *id != "__root__") {
        text(name)?;
        path(dir)?;
    }
    Ok(())
}

fn check_one(conn: &Connection, cfg: &AppConfig, thread_id: &str, cache: &mut Cache) -> Guard {
    let Some(t) = thread_repo::get_thread(conn, thread_id)? else { return Ok(()) };
    text(&t.title)?;
    if let Some(ws) = &t.workspace_id { check_project(conn, cfg, ws)?; }
    if let Some(dir) = &t.workspace_path { path(Path::new(dir))?; }
    if let Some(w) = crate::worktree::store::get(conn, thread_id)? {
        check_worktree(Path::new(&w.path), Some(&w.branch))?;
        path(Path::new(&w.repo_path))?;
    }
    let first = "SELECT content FROM messages WHERE thread_id = ?1 AND role = 'user' ORDER BY seq LIMIT 5";
    column(conn, first, [thread_id])?.iter().try_for_each(|m| text(m))?;
    for s in ledger_repo::owned_sessions(conn, thread_id)? {
        let all = cache.get_or_insert_with(|| inventory::scan_all(cfg));
        let mut found = all.iter().filter(|c| c.cli == s.cli && c.native_id == s.native_id).peekable();
        if found.peek().is_none() && !matches!(inventory::on_disk(cfg, &s.cli, &s.native_id), Ok(false)) {
            return Err(unsure());
        }
        found.try_for_each(|c| check_conversation(c, Some(&t.title), t.workspace_id.as_deref()))?;
    }
    Ok(())
}

pub fn check_thread(conn: &Connection, cfg: &AppConfig, thread_id: &str) -> Guard {
    check_one(conn, cfg, thread_id, &mut None)
}

/// Một phiên trong kiểm kê cùng mọi thread đang gắn hoặc từng tạo ra nó.
pub fn check_linked(conn: &Connection, cfg: &AppConfig, conv: &Conversation) -> Guard {
    check_conversation(conv, conv.thread_title.as_deref(), None)?;
    let sql = "SELECT thread_id FROM thread_cli_sessions WHERE cli = ?1 AND native_id = ?2
        UNION SELECT thread_id FROM native_session_ledger WHERE cli = ?1 AND native_id = ?2 AND thread_id IS NOT NULL";
    let mut cache = None;
    column(conn, sql, [&conv.cli, &conv.native_id])?.iter().try_for_each(|t| check_one(conn, cfg, t, &mut cache))
}

pub fn check_workspace(conn: &Connection, cfg: &AppConfig, ws_id: &str, ws_dir: Option<&Path>) -> Guard {
    check_project(conn, cfg, ws_id)?;
    if let Some(dir) = ws_dir {
        path(dir)?;
        match fs::read_dir(dir) {
            Ok(rd) => for entry in rd {
                let child: PathBuf = entry.map_err(|_| unsure())?.path();
                path(&child)?;
            },
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(_) => return Err(unsure()),
        }
    }
    let mut cache = None;
    let sql = "SELECT id FROM threads WHERE LOWER(workspace_id) = LOWER(?1)";
    column(conn, sql, [ws_id])?.iter().try_for_each(|t| check_one(conn, cfg, t, &mut cache))
}
