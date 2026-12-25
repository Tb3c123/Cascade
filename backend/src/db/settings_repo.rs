//! SQLite repository for orchestrator settings, attachments, and message reads.

use crate::db::thread_repo::MessageRow;
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
pub struct AttachmentRow {
    pub id: String,
    pub thread_id: String,
    pub message_seq: Option<i64>,
    pub storage_key: String,
    pub filename: String,
    pub media_type: String,
    pub size_bytes: i64,
    pub created_at: i64,
}

fn map_err(ctx: &str, e: rusqlite::Error) -> AppError {
    AppError::Internal(format!("{ctx}: {e}"))
}

pub fn get_orchestrator_json(conn: &Connection) -> Result<Option<String>, AppError> {
    conn.query_row(
        "SELECT config_json FROM orchestrator_settings WHERE id = 1",
        [],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| map_err("get_orchestrator_json", e))
}

pub fn save_orchestrator_json(conn: &Connection, config_json: &str, now: i64) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO orchestrator_settings (id, config_json, updated_at)
         VALUES (1, ?1, ?2)
         ON CONFLICT(id) DO UPDATE SET config_json = excluded.config_json, updated_at = excluded.updated_at",
        params![config_json, now],
    )
    .map_err(|e| map_err("save_orchestrator_json", e))?;
    Ok(())
}

pub fn list_messages(
    conn: &Connection,
    thread_id: &str,
    cursor_seq: Option<i64>,
    limit: usize,
) -> Result<Vec<MessageRow>, AppError> {
    let cap = (limit.clamp(1, 100) + 1) as i64;
    let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<MessageRow> {
        Ok(MessageRow {
            id: r.get(0)?, thread_id: r.get(1)?, seq: r.get(2)?, run_id: r.get(3)?,
            role: r.get(4)?, cli: r.get(5)?, content: r.get(6)?, status: r.get(7)?, created_at: r.get(8)?,
        })
    };
    let out = if let Some(cur) = cursor_seq {
        let mut stmt = conn.prepare(
            "SELECT id, thread_id, seq, run_id, role, cli, content, status, created_at
             FROM messages WHERE thread_id = ?1 AND seq > ?2 ORDER BY seq ASC LIMIT ?3",
        ).map_err(|e| map_err("prepare list_messages", e))?;
        let rows = stmt.query_map(params![thread_id, cur, cap], map_row)
            .map_err(|e| map_err("query list_messages", e))?
            .collect::<Result<Vec<_>, _>>().map_err(|e| map_err("collect list_messages", e))?;
        rows
    } else {
        let mut stmt = conn.prepare(
            "SELECT id, thread_id, seq, run_id, role, cli, content, status, created_at
             FROM messages WHERE thread_id = ?1 ORDER BY seq DESC LIMIT ?2",
        ).map_err(|e| map_err("prepare list_messages", e))?;
        let mut rows = stmt.query_map(params![thread_id, cap], map_row)
            .map_err(|e| map_err("query list_messages", e))?
            .collect::<Result<Vec<_>, _>>().map_err(|e| map_err("collect list_messages", e))?;
        rows.reverse();
        rows
    };
    Ok(out)
}

pub fn insert_attachment(conn: &Connection, a: &AttachmentRow) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO attachments
         (id, thread_id, message_seq, storage_key, filename, media_type, size_bytes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![a.id, a.thread_id, a.message_seq, a.storage_key, a.filename, a.media_type, a.size_bytes, a.created_at],
    )
    .map_err(|e| map_err("insert_attachment", e))?;
    Ok(())
}

pub fn get_attachment(conn: &Connection, id: &str) -> Result<Option<AttachmentRow>, AppError> {
    conn.query_row(
        "SELECT id, thread_id, message_seq, storage_key, filename, media_type, size_bytes, created_at
         FROM attachments WHERE id = ?1",
        params![id],
        |r| {
            Ok(AttachmentRow {
                id: r.get(0)?,
                thread_id: r.get(1)?,
                message_seq: r.get(2)?,
                storage_key: r.get(3)?,
                filename: r.get(4)?,
                media_type: r.get(5)?,
                size_bytes: r.get(6)?,
                created_at: r.get(7)?,
            })
        },
    )
    .optional()
    .map_err(|e| map_err("get_attachment", e))
}

pub fn link_attachments(
    conn: &Connection, thread_id: &str, msg_seq: i64, ids: &[String],
) -> Result<Vec<AttachmentRow>, AppError> {
    let mut rows = Vec::new();
    for id in ids {
        let updated = conn.execute(
            "UPDATE attachments SET message_seq = ?1 WHERE id = ?2 AND thread_id = ?3",
            params![msg_seq, id, thread_id],
        ).map_err(|e| map_err("link_attachments", e))?;
        if updated > 0 {
            if let Some(row) = get_attachment(conn, id)? {
                rows.push(row);
            }
        }
    }
    Ok(rows)
}

pub fn format_attachment_prompt(att_dir: &Path, rows: &[AttachmentRow]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let mut prompt = "\n\n[Tệp đính kèm]".to_string();
    for row in rows {
        prompt.push_str(&format!("\n- {} ({}): {}", row.filename, row.media_type,
            att_dir.join(&row.storage_key).display()));
    }
    prompt
}
