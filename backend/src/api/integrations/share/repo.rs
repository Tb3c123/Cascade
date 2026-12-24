//! Lưu trữ & dọn dẹp snapshot báo cáo HTML chia sẻ (TTL 48h, che đường dẫn máy chủ).
use super::seal;
use crate::auth::random_hex;
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub const TTL_SECS: i64 = 48 * 3600;
const MAX_HTML_BYTES: usize = 4 * 1024 * 1024;

#[derive(Serialize)]
pub struct ShareItem {
    pub id: String,
    pub title: String,
    pub source_path: String,
    pub expires_at: i64,
    pub created_at: i64,
    /// `/r/<token>`; `None` với link tạo trước 0.21.3.
    pub url: Option<String>,
}

pub fn hash_token(token: &str) -> String {
    let mut h = Sha256::new();
    h.update(token.as_bytes());
    hex::encode(h.finalize())
}

pub fn snapshot_path(data_dir: &Path, id: &str) -> PathBuf {
    data_dir.join("shares").join(format!("{id}.html"))
}

/// Che đường dẫn tuyệt đối của máy chủ trước khi xuất bản ra ngoài (bỏ qua data: URL).
pub fn sanitize_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(pos) = [rest.find("/mnt/"), rest.find("/DATA/")].into_iter().flatten().min() {
        let before = &rest[..pos];
        let in_data_uri = before.rfind("data:").is_some_and(|d| {
            !before[d..].contains(|c: char| matches!(c, '"' | '\'' | '<' | '>' | ' ' | '\n' | '\r' | ')'))
        });
        out.push_str(before);
        let tail = &rest[pos..];
        let end = tail.find(|c: char| matches!(c, '"' | '\'' | '<' | '>' | ' ' | '\n' | '\r' | ')')).unwrap_or(tail.len());
        if in_data_uri {
            out.push_str(&tail[..end]);
        } else {
            let base = tail[..end].rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or("file");
            out.push_str(&format!("[shared]/{base}"));
        }
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

pub fn purge_expired(conn: &Connection, data_dir: &Path, now: i64) {
    let Ok(mut stmt) = conn.prepare("SELECT id FROM shared_reports WHERE expires_at <= ?1 OR revoked = 1") else { return; };
    let Ok(rows) = stmt.query_map(params![now], |r| r.get::<_, String>(0)) else { return; };
    for id in rows.flatten() {
        let _ = fs::remove_file(snapshot_path(data_dir, &id));
    }
    let _ = conn.execute("DELETE FROM shared_reports WHERE expires_at <= ?1 OR revoked = 1", params![now]);
}

pub fn create(conn: &Connection, data_dir: &Path, key: &[u8; 32], title: &str, source_path: &str, html: &str, now: i64) -> Result<ShareItem, AppError> {
    let clean = sanitize_html(html);
    if clean.len() > MAX_HTML_BYTES {
        return Err(AppError::PayloadTooLarge("Báo cáo chia sẻ vượt quá 4 MB.".into()));
    }
    purge_expired(conn, data_dir, now);
    let id = format!("sh_{}", random_hex::<6>()?);
    let token = random_hex::<16>()?;
    let thash = hash_token(&token);
    let expires_at = now + TTL_SECS;
    let file = snapshot_path(data_dir, &id);
    if let Some(p) = file.parent() {
        fs::create_dir_all(p).map_err(|e| AppError::Internal(format!("mkdir shares: {e}")))?;
    }
    fs::write(&file, clean.as_bytes()).map_err(|e| AppError::Internal(format!("write share: {e}")))?;
    conn.execute(
        "INSERT INTO shared_reports (id, token_hash, title, source_path, expires_at, created_at, token_enc) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, thash, title.trim(), source_path, expires_at, now, seal::seal(key, &id, &token)],
    ).map_err(|e| AppError::Internal(format!("insert share: {e}")))?;
    let url = Some(format!("/r/{token}"));
    Ok(ShareItem { id, title: title.trim().into(), source_path: source_path.into(), expires_at, created_at: now, url })
}

pub fn list_active(conn: &Connection, key: &[u8; 32], source_path: Option<&str>, now: i64) -> Result<Vec<ShareItem>, AppError> {
    let sql = "SELECT id, title, source_path, expires_at, created_at, token_enc FROM shared_reports
               WHERE revoked = 0 AND expires_at > ?1 AND (?2 IS NULL OR source_path = ?2)
               ORDER BY created_at DESC LIMIT 20";
    let mut stmt = conn.prepare(sql).map_err(|e| AppError::Internal(format!("prepare list shares: {e}")))?;
    let rows = stmt.query_map(params![now, source_path], |r| {
        let id: String = r.get(0)?;
        let token = r.get::<_, Option<String>>(5)?.and_then(|enc| seal::open(key, &id, &enc));
        Ok(ShareItem {
            id, title: r.get(1)?, source_path: r.get(2)?, expires_at: r.get(3)?, created_at: r.get(4)?,
            url: token.map(|t| format!("/r/{t}")),
        })
    }).map_err(|e| AppError::Internal(format!("query list shares: {e}")))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| AppError::Internal(format!("collect shares: {e}")))
}

pub fn revoke(conn: &Connection, data_dir: &Path, id: &str) -> Result<bool, AppError> {
    let changed = conn.execute("UPDATE shared_reports SET revoked = 1 WHERE id = ?1", params![id])
        .map_err(|e| AppError::Internal(format!("revoke share: {e}")))?;
    let _ = fs::remove_file(snapshot_path(data_dir, id));
    Ok(changed > 0)
}

/// Thu hồi toàn bộ link chưa bị thu hồi và xóa snapshot tương ứng.
pub fn revoke_all(conn: &Connection, data_dir: &Path) -> Result<usize, AppError> {
    let mut stmt = conn.prepare("UPDATE shared_reports SET revoked = 1 WHERE revoked = 0 RETURNING id")
        .map_err(|e| AppError::Internal(format!("prepare revoke all: {e}")))?;
    let ids = stmt.query_map([], |r| r.get::<_, String>(0))
        .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
        .map_err(|e| AppError::Internal(format!("revoke all shares: {e}")))?;
    for id in &ids {
        let _ = fs::remove_file(snapshot_path(data_dir, id));
    }
    Ok(ids.len())
}

pub fn find_valid(conn: &Connection, token_hash: &str, now: i64) -> Result<Option<(String, i64, bool)>, AppError> {
    conn.query_row(
        "SELECT id, expires_at, revoked FROM shared_reports WHERE token_hash = ?1",
        params![token_hash],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)? != 0)),
    ).optional().map_err(|e| AppError::Internal(format!("find share: {e}")))
        .map(|opt| opt.map(|(id, exp, rev)| (id, exp, rev || exp <= now)))
}
