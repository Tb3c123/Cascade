//! Xoá an toàn: tự kiểm kê lại, chỉ xoá id khớp kiểm kê, agy/codex dùng lệnh chính chủ.

use super::{agy_home, inventory, protect, Conversation};
use crate::config::AppConfig;
use crate::db::{ledger_repo, Db};
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

#[derive(Deserialize)]
pub struct Target { pub cli: String, pub native_id: String }

#[derive(Serialize)]
pub struct Outcome {
    pub cli: String,
    pub native_id: String,
    pub ok: bool,
    pub bytes: u64,
    pub error: Option<String>,
}

fn refusal(c: &Conversation, unlock: &[String]) -> Option<&'static str> {
    match c.lock {
        Some("running") => Some("Phiên đang chạy."),
        Some("recent") => Some("Phiên vừa được dùng trong 10 phút."),
        Some("unknown") => Some("Không đọc được trạng thái phiên."),
        Some(_) if !unlock.contains(&c.native_id) => Some("Phiên được ghim, cần mở khoá riêng."),
        _ => None,
    }
}

pub async fn delete(db: &Db, config: &AppConfig, targets: &[Target], unlock: &[String], dry_run: bool) -> Result<Vec<Outcome>, AppError> {
    let preview = if dry_run { inventory::collect(db, config).await? } else { Vec::new() };
    // Xoá thật mà dính OracleAgent thì từ chối cả yêu cầu (409) trước khi chạm mục nào.
    if !dry_run {
        for c in inventory::collect(db, config).await?.into_iter()
            .filter(|c| targets.iter().any(|t| t.cli == c.cli && t.native_id == c.native_id)) {
            guard(db, config, c).await?;
        }
    }
    let mut out = Vec::new();
    for t in targets {
        // Kiểm kê lại ngay trước mỗi lần xoá: phiên có thể vừa được mở trong lúc xoá mục trước.
        let fresh = if dry_run { Vec::new() } else { inventory::collect(db, config).await? };
        let result = match pick(if dry_run { &preview } else { &fresh }, t, unlock) {
            Err(why) => Err(why),
            Ok(c) => match guard(db, config, c.clone()).await {
                Err(e) => Err(e.to_string()),
                Ok(()) if dry_run => Ok(c.bytes),
                Ok(()) => remove(config, c).await,
            },
        };
        if result.is_ok() && !dry_run {
            let (cli, id) = (t.cli.clone(), t.native_id.clone());
            db.run(move |conn| ledger_repo::forget(conn, &cli, &id)).await?;
        }
        out.push(Outcome {
            cli: t.cli.clone(), native_id: t.native_id.clone(), ok: result.is_ok(),
            bytes: *result.as_ref().unwrap_or(&0), error: result.err(),
        });
    }
    Ok(out)
}

async fn guard(db: &Db, config: &AppConfig, c: Conversation) -> Result<(), AppError> {
    let cfg = config.clone();
    db.run(move |conn| protect::check_linked(conn, &cfg, &c)).await
}

fn pick<'a>(all: &'a [Conversation], t: &Target, unlock: &[String]) -> Result<&'a Conversation, String> {
    let mut found = all.iter().filter(|c| c.cli == t.cli && c.native_id == t.native_id);
    let c = found.next().ok_or("Không tìm thấy phiên.")?;
    if found.next().is_some() {
        return Err("Có nhiều bản cùng id, không xoá để tránh nhầm.".into());
    }
    refusal(c, unlock).map_or(Ok(c), |why| Err(why.into()))
}

/// Mọi thành phần dưới `root` phải là thư mục/tệp thật, không qua symlink.
pub(crate) fn contained(root: &Path, p: &Path) -> bool {
    let Ok(rel) = p.strip_prefix(root) else { return false };
    match (fs::canonicalize(root), fs::canonicalize(p)) {
        (Ok(base), Ok(real)) => real == base.join(rel),
        _ => false,
    }
}

/// Xoá các tệp còn tồn tại; kiểm tra hết trước khi xoá, tệp chính xoá sau cùng.
fn wipe(root: &Path, paths: &[PathBuf]) -> Result<(), String> {
    let present: Vec<&PathBuf> = paths.iter().filter(|p| fs::symlink_metadata(p).is_ok()).collect();
    if let Some(bad) = present.iter().find(|p| !contained(root, p)) {
        return Err(format!("Đường dẫn đi qua symlink, không xoá: {}", bad.display()));
    }
    for p in present.into_iter().rev() {
        let res = if p.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) };
        res.map_err(|e| format!("Không xoá được {}: {e}", p.display()))?;
    }
    Ok(())
}

/// Trả số byte đã giải phóng; chỉ thành công khi không còn tệp nào của phiên.
pub(crate) async fn remove(config: &AppConfig, c: &Conversation) -> Result<u64, String> {
    protect::check_conversation(c, c.thread_title.as_deref(), None).map_err(|e| e.to_string())?;
    let id = c.native_id.as_str();
    match c.cli.as_str() {
        "agy" => {
            // Cờ phải đứng trước mã: agy coi mọi thứ sau mã là mã tiếp theo ("--yes not found").
            run(Command::new(&config.agy_bin).args(["conversations", "clean", "--yes", id])).await?;
            if c.paths.first().is_some_and(|p| p.exists()) {
                return Err("agy báo xong nhưng tệp hội thoại vẫn còn.".into());
            }
            wipe(&agy_home(config), &c.paths)?;
        }
        "codex" => run(Command::new(&config.codex_bin).env("CODEX_HOME", &config.codex_home).args(["delete", "--force", id])).await?,
        "claude" => wipe(&config.claude_home, &c.paths)?,
        _ => return Err("CLI không hỗ trợ.".into()),
    }
    if c.paths.iter().any(|p| fs::symlink_metadata(p).is_ok()) {
        return Err("Còn tệp của phiên chưa được xoá.".into());
    }
    Ok(c.bytes)
}
async fn run(cmd: &mut Command) -> Result<(), String> {
    cmd.stdin(Stdio::null()).kill_on_drop(true);
    let out = tokio::time::timeout(Duration::from_secs(60), cmd.output()).await
        .map_err(|_| "CLI xoá quá 60 giây.".to_string())?.map_err(|e| format!("Không chạy được CLI: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&out.stderr).trim().chars().take(200).collect())
}
