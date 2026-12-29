//! Đọc nguyên văn một đoạn lịch sử theo `ref`, có trần dung lượng và con trỏ đọc tiếp.
use super::{access::{reach, VISIBLE}, db_err, normalize, segments::one_line};
use crate::error::AppError;
use rusqlite::{named_params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};

/// Trần của toàn bộ JSON trả về.
pub const MAX_BYTES: usize = 16 * 1024;
/// Chừa cho tiêu đề chat, con trỏ `next` và phần khung JSON.
const ENVELOPE: usize = 700;
/// Phần khung của một tin (vai trò, giờ, ref).
const ITEM: usize = 220;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ReadReq {
    pub thread_id: String,
    /// `thr_x`, `thr_x#12`, hoặc `thr_x#12@800` (đọc tiếp tin 12 từ ký tự 800, lấy từ `next`).
    #[serde(rename = "ref")]
    pub reference: String,
    pub around: Option<i64>,
    pub from_seq: Option<i64>,
    pub to_seq: Option<i64>,
}

struct Ref<'a> { thread: &'a str, seq: Option<i64>, offset: Option<usize> }

fn parse(raw: &str) -> Option<Ref<'_>> {
    let raw = raw.trim();
    let Some((thread, at)) = raw.split_once('#') else { return Some(Ref { thread: raw, seq: None, offset: None }) };
    let (seq, offset) = match at.split_once('@') {
        Some((seq, offset)) => (seq, Some(offset.parse().ok()?)),
        None => (at, None),
    };
    Some(Ref { thread, seq: Some(seq.parse().ok()?), offset })
}

/// Khoảng `seq` cần đọc: con trỏ đọc tiếp, rồi `from_seq`/`to_seq`, rồi `around` tin quanh `ref`.
fn range(r: &Ref, req: &ReadReq) -> (i64, i64) {
    let to = req.to_seq.unwrap_or(i64::MAX);
    match r.seq {
        Some(seq) if r.offset.is_some() => (seq, to),
        Some(seq) if req.from_seq.is_none() && req.to_seq.is_none() => {
            let around = req.around.unwrap_or(2).clamp(0, 20);
            (seq.saturating_sub(around), seq.saturating_add(around))
        }
        _ => (req.from_seq.or(r.seq.filter(|seq| *seq <= to)).unwrap_or(1), to),
    }
}

/// Số byte của ký tự khi nằm trong chuỗi JSON.
fn json_cost(c: char) -> usize {
    match c {
        '"' | '\\' | '\n' | '\r' | '\t' => 2,
        c if c.is_control() => 6,
        c => c.len_utf8(),
    }
}

pub fn read(conn: &Connection, req: &ReadReq) -> Result<Value, AppError> {
    let r = parse(&req.reference).filter(|r| !r.thread.is_empty())
        .ok_or_else(|| AppError::BadRequest("ref không hợp lệ, cần dạng thr_x#seq.".into()))?;
    let reach = reach(conn, &req.thread_id, true)?;
    let title: Option<String> = conn.query_row(
        &format!("SELECT t.title FROM threads t WHERE t.id = :id AND {VISIBLE}"),
        named_params! { ":id": r.thread, ":me": reach.thread_id, ":ws": reach.workspace }, |row| row.get(0),
    ).optional().map_err(db_err)?;
    // Chat không tồn tại và chat ngoài phạm vi trả cùng một câu.
    let title = title.ok_or_else(|| AppError::NotFound("Không có chat này trong phạm vi được đọc.".into()))?;
    let (from, to) = range(&r, req);
    let mut stmt = conn.prepare(
        "SELECT seq, role, COALESCE(cli, ''), content, strftime('%Y-%m-%d %H:%M', created_at, 'unixepoch', '+7 hours') FROM messages
         WHERE thread_id = ?1 AND seq BETWEEN ?2 AND ?3 AND status NOT IN ('pending','streaming') ORDER BY seq",
    ).map_err(db_err)?;
    let mut rows = stmt.query(rusqlite::params![r.thread, from, to]).map_err(db_err)?;
    let (mut items, mut next, mut left) = (Vec::new(), None, MAX_BYTES - ENVELOPE);
    while let Some(row) = rows.next().map_err(db_err)? {
        let seq: i64 = row.get(0).map_err(db_err)?;
        let skip = r.offset.filter(|_| Some(seq) == r.seq).unwrap_or(0);
        let body = normalize::clean(&row.get::<_, String>(3).map_err(db_err)?);
        let rest: String = body.chars().skip(skip).collect();
        if rest.is_empty() { continue; }
        let mut room = left.saturating_sub(ITEM);
        let text: String = rest.chars().take_while(|c| {
            let cost = json_cost(*c);
            let fits = cost <= room;
            if fits { room -= cost; }
            fits
        }).collect();
        let whole = text.len() == rest.len();
        // Còn quá ít chỗ thì để trọn tin này cho lần đọc sau, trừ khi nó là tin đầu tiên.
        if !whole && !items.is_empty() && left < MAX_BYTES / 8 {
            next = Some(format!("{}#{seq}@{skip}", r.thread));
            break;
        }
        if !whole { next = Some(format!("{}#{seq}@{}", r.thread, skip + text.chars().count())); }
        let who: String = row.get(2).map_err(db_err)?;
        items.push(json!({ "seq": seq, "role": row.get::<_, String>(1).map_err(db_err)?, "cli": who,
            "time": row.get::<_, String>(4).map_err(db_err)?, "text": text, "partial": !whole || skip > 0 }));
        if !whole { break; }
        left = room;
    }
    let next = next.map(|at| if req.to_seq.is_some() || to != i64::MAX { json!({ "ref": at, "to_seq": to }) } else { json!({ "ref": at }) });
    Ok(json!({ "thread": r.thread, "title": one_line(&title, 80), "items": items, "next": next }))
}
