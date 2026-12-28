//! Khóa phạm vi ghi (`scope`) theo cây mã thật, để hai worker không ghi đè nhau.
//! `None` = cả repo, `[]` = chỉ đọc, `["backend/"]` = chỉ ghi trong các thư mục đó (tính từ `cwd`).
use crate::error::AppError;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct ScopeLocks {
    next: AtomicU64,
    held: Mutex<Vec<(u64, Vec<PathBuf>)>>,
}

/// Giữ khóa tới khi bị bỏ (kể cả khi worker lỗi hay panic).
pub struct ScopeGuard {
    locks: Arc<ScopeLocks>,
    id: u64,
}

impl Drop for ScopeGuard {
    fn drop(&mut self) {
        self.locks.held.lock().unwrap_or_else(|e| e.into_inner()).retain(|(id, _)| *id != self.id);
    }
}

impl ScopeLocks {
    /// `check = false`: chỉ ghi nhận để job khác né (lời gọi đồng bộ cũ không khai scope, không bao giờ bị từ chối).
    pub(super) fn hold(self: &Arc<Self>, paths: Vec<PathBuf>, check: bool) -> Result<ScopeGuard, AppError> {
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        let clash = |a: &PathBuf| held.iter().flat_map(|(_, list)| list).any(|b| a.starts_with(b) || b.starts_with(a));
        if let Some(path) = paths.iter().find(|p| check && clash(p)) {
            return Err(AppError::Conflict(format!(
                "Phạm vi ghi {} đang bị worker khác giữ. Chờ job đó xong (wait_delegate) hoặc chọn scope không trùng.",
                path.display()
            )));
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        held.push((id, paths));
        Ok(ScopeGuard { locks: Arc::clone(self), id })
    }
}

pub(super) fn validate(scope: &[String]) -> Result<(), AppError> {
    let ok = |s: &String| !s.trim().is_empty() && Path::new(s).components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
    match scope.iter().find(|s| !ok(s)) {
        Some(bad) => Err(AppError::BadRequest(format!("scope phải là đường dẫn tương đối, không có `..`: {bad:?}"))),
        None => Ok(()),
    }
}

fn real(path: PathBuf) -> PathBuf {
    std::fs::canonicalize(&path).unwrap_or_else(|_| path.components().filter(|c| *c != Component::CurDir).collect())
}

/// Đường dẫn thật mà worker được ghi (đã gỡ liên kết mềm).
pub(super) fn write_paths(cwd: &Path, scope: Option<&[String]>) -> Vec<PathBuf> {
    let cwd = real(cwd.to_path_buf());
    match scope {
        Some(list) => list.iter().map(|s| real(cwd.join(s))).collect(),
        None => vec![cwd.ancestors().find(|p| p.join(".git").exists()).unwrap_or(&cwd).to_path_buf()],
    }
}

/// Lời dặn thêm vào prompt để worker biết giới hạn của mình.
pub(super) fn prompt_note(scope: Option<&[String]>, parallel: bool) -> String {
    match scope {
        Some([]) => "\n\n[Phạm vi: chỉ đọc. Không tạo, sửa hay xóa tệp; không commit.]".into(),
        Some(list) => format!("\n\n[Phạm vi được ghi: {}. Không sửa ngoài phạm vi; không commit hay push.]", list.join(", ")),
        None if parallel => "\n\n[Đang chạy song song với worker khác: không commit hay push.]".into(),
        None => String::new(),
    }
}
