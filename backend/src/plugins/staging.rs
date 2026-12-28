//! Bản xem trước ở `plugins/.staging/<nonce>/`: `tree/` và `staging.json`, hết hạn sau 30 phút.

use super::{clone, manifest, repo_url, tree, FileRec, Manifest};
use crate::auth::unix_now;
use crate::config::AppConfig;
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const TTL: i64 = 30 * 60;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Staging {
    pub url: String,
    pub sha: String,
    pub created_at: i64,
    pub plugin_id: String,
    pub repo: String,
    pub files: Vec<FileRec>,
    pub symlinks: Vec<String>,
}

fn io(e: std::io::Error) -> AppError { AppError::Internal(format!("Plugin staging: {e}")) }
fn root(cfg: &AppConfig) -> PathBuf { cfg.data_dir.join("plugins").join(".staging") }

async fn build(dir: &Path, repo: &repo_url::Repo, source: &str, protocol: &str) -> Result<(Staging, Manifest), AppError> {
    let (home, git, out) = (dir.join("home"), dir.join("repo"), dir.join("tree"));
    fs::create_dir_all(&home).map_err(io)?;
    clone::shallow(source, &home, &git, protocol).await?;
    let sha = clone::head(&home, &git, protocol).await?;
    let listed = tree::parse(&clone::ls_tree(&home, &git, protocol).await?)?;
    let oids: Vec<&str> = listed.files.iter().map(|f| f.oid.as_str()).collect();
    tree::write(&out, &listed.files, &clone::blobs(&home, &git, protocol, &oids).await?)?;
    for d in [&git, &home] { fs::remove_dir_all(d).map_err(io)?; }
    let found = manifest::parse(&out, &listed, &repo.plugin_id, &repo.repo)?;
    let meta = Staging {
        url: repo.url.clone(), sha, created_at: unix_now(), plugin_id: repo.plugin_id.clone(), repo: repo.repo.clone(),
        files: listed.files, symlinks: listed.symlinks,
    };
    let raw = serde_json::to_string(&meta).map_err(|e| AppError::Internal(e.to_string()))?;
    crate::skills::store::write_private(&dir.join("staging.json"), &raw)?;
    Ok((meta, found))
}

/// `source`/`protocol` chỉ khác `repo.url`/`https` trong test.
pub async fn create(cfg: &AppConfig, repo: &repo_url::Repo, source: &str, protocol: &str) -> Result<(String, Staging, Manifest), AppError> {
    cleanup(cfg);
    let mut nonce = [0u8; 16];
    getrandom::getrandom(&mut nonce).map_err(|e| AppError::Internal(e.to_string()))?;
    let id = hex::encode(nonce);
    let dir = root(cfg).join(&id);
    match build(&dir, repo, source, protocol).await {
        Ok((meta, found)) => Ok((id, meta, found)),
        Err(e) => {
            let _ = fs::remove_dir_all(&dir);
            Err(e)
        }
    }
}

/// Đọc lại bản xem trước; trả thư mục staging, metadata và manifest dựng từ `tree/`.
pub fn open(cfg: &AppConfig, id: &str) -> Result<(PathBuf, Staging, Manifest), AppError> {
    let gone = || AppError::Gone("Bản xem trước không còn hoặc đã hết hạn. Hãy xem trước lại.".into());
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) { return Err(gone()); }
    let dir = root(cfg).join(id);
    let meta: Staging = fs::read_to_string(dir.join("staging.json")).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).ok_or_else(gone)?;
    if unix_now() - meta.created_at > TTL || !dir.join("tree").is_dir() { return Err(gone()); }
    let listed = tree::Tree { files: meta.files.clone(), symlinks: meta.symlinks.clone() };
    let found = manifest::parse(&dir.join("tree"), &listed, &meta.plugin_id, &meta.repo)?;
    Ok((dir, meta, found))
}

pub fn cleanup(cfg: &AppConfig) {
    for e in fs::read_dir(root(cfg)).into_iter().flatten().flatten() {
        let created = fs::read_to_string(e.path().join("staging.json")).ok()
            .and_then(|s| serde_json::from_str::<Staging>(&s).ok()).map(|m| m.created_at);
        // Chưa có staging.json: có thể đang clone, chỉ dọn khi thư mục đã cũ.
        let old = match created {
            Some(at) => unix_now() - at > TTL,
            None => e.metadata().and_then(|m| m.modified()).ok()
                .and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > TTL as u64),
        };
        if old { let _ = fs::remove_dir_all(e.path()); }
    }
}
