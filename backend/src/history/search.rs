//! Tìm trong lịch sử chat: cụm từ → đủ mọi từ → có từ nào đó.
use super::{access::{reach, Reach, VISIBLE}, db_err, normalize, segments::one_line};
use crate::error::AppError;
use rusqlite::{named_params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};

/// Trần của toàn bộ JSON trả về.
pub const MAX_BYTES: usize = 6 * 1024;
const SNIPPET_CHARS: usize = 240;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct SearchReq {
    pub thread_id: String,
    pub query: String,
    /// `project` (mặc định) hoặc `chat`.
    pub scope: Option<String>,
    pub limit: Option<i64>,
}

/// Mỗi từ nằm trong ngoặc kép nên không ký tự nào của câu tìm thành cú pháp FTS5.
fn quoted(terms: &[String], join: &str, prefix: bool) -> String {
    terms.iter().map(|t| format!("\"{t}\"{}", if prefix && t.chars().count() >= 3 { "*" } else { "" })).collect::<Vec<_>>().join(join)
}

pub fn search(conn: &Connection, req: &SearchReq) -> Result<Value, AppError> {
    let whole_project = match req.scope.as_deref().unwrap_or("project") {
        "project" => true,
        "chat" => false,
        other => return Err(AppError::BadRequest(format!("scope không hợp lệ: {other} (chỉ nhận project hoặc chat)"))),
    };
    let terms = normalize::terms(&req.query);
    if terms.is_empty() { return Err(AppError::BadRequest("Câu tìm cần ít nhất một chữ hoặc số.".into())); }
    let reach = reach(conn, &req.thread_id, whole_project)?;
    let limit = req.limit.unwrap_or(5).clamp(1, 10) as usize;
    let mut ids = matching(conn, &reach, &format!("\"{}\"", terms.join(" ")), limit)?;
    if ids.len() < limit && terms.len() > 1 {
        for id in matching(conn, &reach, &quoted(&terms, " AND ", false), limit)? {
            if ids.len() < limit && !ids.contains(&id) { ids.push(id); }
        }
    }
    if ids.is_empty() { ids = matching(conn, &reach, &quoted(&normalize::pieces(&terms), " OR ", true), limit)?; }
    let (mut items, mut truncated) = (Vec::new(), false);
    let mut size = json!({ "items": [], "truncated": false }).to_string().len();
    for id in ids {
        let item = describe(conn, &id, &terms)?;
        size += item.to_string().len() + 1;
        if size > MAX_BYTES { truncated = true; break; }
        items.push(item);
    }
    Ok(json!({ "items": items, "truncated": truncated }))
}

/// Mã tin khớp, sát nhất trước. Bỏ câu hỏi của lượt đang chạy vì nó luôn khớp với chính nó.
fn matching(conn: &Connection, reach: &Reach, query: &str, limit: usize) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT d.message_id FROM message_fts CROSS JOIN message_docs d ON d.doc_id = message_fts.rowid
           CROSS JOIN threads t ON t.id = d.thread_id
         WHERE message_fts MATCH :q AND {VISIBLE} AND NOT (d.thread_id = :me AND d.seq >= COALESCE(
           (SELECT MIN(seq) - 1 FROM messages WHERE thread_id = :me AND status IN ('pending','streaming')), 9223372036854775807))
         ORDER BY bm25(message_fts, 1.0, 0.6), t.updated_at DESC, d.seq DESC LIMIT :n"
    )).map_err(db_err)?;
    let rows = stmt.query_map(named_params! { ":q": query, ":me": reach.thread_id, ":ws": reach.workspace, ":n": limit as i64 }, |r| r.get(0))
        .map_err(db_err)?;
    rows.collect::<Result<_, _>>().map_err(db_err)
}

fn describe(conn: &Connection, message_id: &str, terms: &[String]) -> Result<Value, AppError> {
    conn.query_row(
        "SELECT m.thread_id, m.seq, m.role, m.content, t.title, t.archived_at IS NOT NULL,
                strftime('%Y-%m-%d %H:%M', m.created_at, 'unixepoch', '+7 hours')
         FROM messages m JOIN threads t ON t.id = m.thread_id WHERE m.id = ?1",
        [message_id],
        |r| {
            let (thread, seq): (String, i64) = (r.get(0)?, r.get(1)?);
            Ok(json!({
                "ref": format!("{thread}#{seq}"), "title": one_line(&r.get::<_, String>(4)?, 80), "time": r.get::<_, String>(6)?,
                "role": r.get::<_, String>(2)?, "archived": r.get::<_, bool>(5)?,
                "snippet": snippet(&normalize::clean(&r.get::<_, String>(3)?), terms),
            }))
        },
    ).map_err(db_err)
}

/// Đoạn quanh từ dài nhất tìm được; không thấy thì lấy đầu tin.
pub fn snippet(body: &str, terms: &[String]) -> String {
    let text: Vec<char> = body.split_whitespace().collect::<Vec<_>>().join(" ").chars().collect();
    if text.len() <= SNIPPET_CHARS { return text.into_iter().collect(); }
    let folded: Vec<char> = text.iter().map(|c| normalize::fold_char(*c)).collect();
    let mut wanted: Vec<Vec<char>> = terms.iter().map(|t| t.chars().collect()).collect();
    wanted.sort_by_key(|t| std::cmp::Reverse(t.len()));
    let hit = wanted.iter().find_map(|t| folded.windows(t.len()).position(|w| w == t.as_slice())).unwrap_or(0);
    let room = SNIPPET_CHARS - 2;
    let start = hit.saturating_sub(room / 3).min(text.len() - room);
    let mut out: String = if start > 0 { "…".into() } else { String::new() };
    out.extend(&text[start..start + room]);
    if start + room < text.len() { out.push('…'); }
    out
}
