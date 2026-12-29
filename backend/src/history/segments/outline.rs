//! Tệp, commit của chặng và mục lục rút gọn để chèn vào prompt.
use super::one_line;
use crate::error::AppError;
use crate::history::db_err;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

const MAX_FILES: usize = 20;
const MAX_COMMITS: usize = 10;
const LINE_CHARS: usize = 200;

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Meta { files: Vec<String>, commits: Vec<String> }

fn merge(old: &mut Vec<String>, new: &[String], max: usize) {
    old.retain(|x| !new.contains(x));
    old.extend(new.iter().cloned());
    old.drain(..old.len().saturating_sub(max));
}

/// Cộng tệp và commit của lượt vừa xong vào chặng đang mở, giữ các mục mới nhất.
pub fn record_changes(conn: &Connection, thread_id: &str, files: &[String], commits: &[String]) -> Result<(), AppError> {
    if files.is_empty() && commits.is_empty() { return Ok(()); }
    let row: Option<(i64, Option<String>)> = conn.query_row(
        "SELECT id, meta_json FROM thread_segments WHERE thread_id = ?1 AND end_seq IS NULL ORDER BY start_seq DESC LIMIT 1",
        [thread_id], |r| Ok((r.get(0)?, r.get(1)?)),
    ).optional().map_err(db_err)?;
    let Some((id, raw)) = row else { return Ok(()) };
    let mut meta = parse(raw.as_deref());
    merge(&mut meta.files, files, MAX_FILES);
    merge(&mut meta.commits, commits, MAX_COMMITS);
    let json = serde_json::to_string(&meta).map_err(|e| AppError::Internal(format!("segment meta: {e}")))?;
    conn.execute("UPDATE thread_segments SET meta_json = ?2 WHERE id = ?1", params![id, json]).map_err(db_err)?;
    Ok(())
}

fn parse(raw: Option<&str>) -> Meta {
    raw.and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default()
}

pub struct Outline {
    pub total: usize,
    /// Lúc bắt đầu chặng đang mở.
    pub started_at: Option<i64>,
    /// Các chặng gần nhất, cũ trước mới sau.
    pub lines: Vec<String>,
}

pub fn outline(conn: &Connection, thread_id: &str, max: usize) -> Result<Outline, AppError> {
    let mut stmt = conn.prepare(
        "SELECT start_seq, end_seq, title, meta_json, strftime('%d/%m %H:%M', started_at, 'unixepoch', '+7 hours'), started_at
         FROM thread_segments WHERE thread_id = ?1 ORDER BY start_seq",
    ).map_err(db_err)?;
    let mut started_at = None;
    let mut lines = stmt.query_map([thread_id], |r| {
        let (start, end): (i64, Option<i64>) = (r.get(0)?, r.get(1)?);
        if end.is_none() { started_at = Some(r.get(5)?); }
        let (title, meta): (Option<String>, Option<String>) = (r.get(2)?, r.get(3)?);
        Ok((start, end, title, meta, r.get::<_, String>(4)?))
    }).map_err(db_err)?.enumerate().map(|(i, row)| {
        let (start, end, title, meta, at) = row.map_err(db_err)?;
        let meta = parse(meta.as_deref());
        let mut line = format!("- Chặng {} (#{start}–{}, {at}): {}", i + 1,
            end.map_or("nay".into(), |e| format!("#{e}")), one_line(title.as_deref().unwrap_or("việc được giao tự động"), 90));
        let names: Vec<&str> = meta.files.iter().rev().take(4).map(|f| f.rsplit('/').next().unwrap_or(f)).collect();
        if !names.is_empty() { line.push_str(&format!(" · tệp: {}", names.join(", "))); }
        if let Some(c) = meta.commits.last() { line.push_str(&format!(" · commit: {c}")); }
        Ok(one_line(&line, LINE_CHARS))
    }).collect::<Result<Vec<_>, AppError>>()?;
    let total = lines.len();
    lines.drain(..total.saturating_sub(max));
    Ok(Outline { total, started_at, lines })
}
