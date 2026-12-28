//! Chép cả thư mục một skill sang `active-skills/`: bỏ mục ẩn, symlink và tệp chỉ dẫn của CLI; có giới hạn
//! số tệp và dung lượng; tệp không đổi thì không ghi lại. Đích là bản sao đúng, phần thừa bị gỡ.

use super::store::write_atomic;
use crate::error::AppError;
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

const MAX_FILES: usize = 200;
const MAX_FILE: u64 = 2 * 1024 * 1024;
const MAX_TOTAL: u64 = 10 * 1024 * 1024;
const MAX_DEPTH: usize = 8;
/// CLI tự nạp các tệp này làm chỉ dẫn nên không được đi kèm skill.
const INSTRUCTIONS: [&str; 3] = ["CLAUDE.md", "AGENTS.md", "GEMINI.md"];

struct Budget { files: usize, bytes: u64 }

fn io(e: std::io::Error) -> AppError { AppError::Internal(format!("active-skills: {e}")) }

fn skipped(name: &str) -> bool {
    name.starts_with('.') || INSTRUCTIONS.iter().any(|x| x.eq_ignore_ascii_case(name))
}

fn remove(path: &Path) -> Result<(), AppError> {
    let Ok(meta) = fs::symlink_metadata(path) else { return Ok(()) };
    if meta.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) }.map_err(io)
}

/// Thư mục thật; tệp hay symlink đang chiếm chỗ thì gỡ trước để không ghi xuyên ra ngoài.
fn real_dir(path: &Path) -> Result<(), AppError> {
    if fs::symlink_metadata(path).is_ok_and(|m| !m.is_dir()) { remove(path)?; }
    fs::create_dir_all(path).map_err(io)
}

fn put(path: &Path, body: &[u8], mode: u32) -> Result<(), AppError> {
    let same = fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && m.len() == body.len() as u64)
        && fs::read(path).is_ok_and(|old| old == body);
    if same { return Ok(()); }
    if fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()) { remove(path)?; }
    write_atomic(path, body, mode)
}

fn mode_of(meta: &fs::Metadata) -> u32 {
    #[cfg(unix)]
    if std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o111 != 0 { return 0o700; }
    let _ = meta;
    0o600
}

fn walk(src: &Path, dst: &Path, depth: usize, budget: &mut Budget) -> Result<HashSet<OsString>, AppError> {
    let mut kept = HashSet::new();
    let mut entries: Vec<_> = fs::read_dir(src).map_err(io)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name();
        // `SKILL.md` gốc do `copy` ghi từ nội dung đã kiểm.
        if skipped(&name.to_string_lossy()) || (depth == 0 && name == "SKILL.md") { continue; }
        let (Ok(kind), Ok(meta)) = (e.file_type(), e.metadata()) else { continue };
        let target = dst.join(&name);
        if kind.is_dir() && depth < MAX_DEPTH {
            real_dir(&target)?;
            let inner = walk(&e.path(), &target, depth + 1, budget)?;
            prune(&target, &inner)?;
        } else if kind.is_file() {
            if budget.files == 0 || meta.len() > MAX_FILE.min(budget.bytes) {
                tracing::warn!("Bỏ qua tệp skill vượt giới hạn: {}", e.path().display());
                continue;
            }
            let Ok(body) = fs::read(e.path()) else { continue };
            budget.files -= 1;
            budget.bytes = budget.bytes.saturating_sub(body.len() as u64);
            put(&target, &body, mode_of(&meta))?;
        } else {
            continue;
        }
        kept.insert(name);
    }
    Ok(kept)
}

fn prune(dir: &Path, kept: &HashSet<OsString>) -> Result<(), AppError> {
    for e in fs::read_dir(dir).map_err(io)?.flatten() {
        if !kept.contains(&e.file_name()) { remove(&e.path())?; }
    }
    Ok(())
}

pub(super) fn copy(src: &Path, dst: &Path, skill_md: &str) -> Result<(), AppError> {
    real_dir(dst)?;
    put(&dst.join("SKILL.md"), skill_md.as_bytes(), 0o600)?;
    let mut budget = Budget { files: MAX_FILES, bytes: MAX_TOTAL };
    let mut kept = walk(src, dst, 0, &mut budget)?;
    kept.insert("SKILL.md".into());
    prune(dst, &kept)
}
