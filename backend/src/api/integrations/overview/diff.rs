//! Diff cho tab Review. Phạm vi: `uncommitted` (so với HEAD, kể cả tệp mới chưa add),
//! `turn` (từ HEAD lúc bắt đầu lượt gần nhất của thread, gồm cả commit trong lượt), `branch` (chat làm trên
//! worktree: từ chỗ tách khỏi nhánh gốc) và `last` (commit gần nhất). Chat có worktree thì đọc diff trong worktree.
//! Diff bị cắt ở ranh giới tệp khi vượt `MAX_BYTES`; tệp mới lớn hơn `MAX_NEW_FILE` chỉ ghi tên.

use crate::api::integrations::stitch::resolve_ws_dir_state;
use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use crate::orchestrator::turn_end;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use crate::worktree::{ops::merge_base, store};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const MAX_BYTES: usize = 400_000;
const MAX_NEW_FILE: u64 = 200_000;
const MAX_UNTRACKED: usize = 40;

#[derive(Deserialize)]
pub struct DiffQuery {
    pub workspace_id: Option<String>,
    pub thread_id: Option<String>,
    pub scope: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct DiffOut {
    pub scope: &'static str,
    pub base: Option<String>,
    pub diff: String,
    pub truncated: bool,
    pub skipped: Vec<String>,
    /// Tổng số tệp mới bị bỏ qua; `skipped` chỉ giữ tối đa `MAX_UNTRACKED` tên đầu.
    pub skipped_count: usize,
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(dir).args(["-c", "core.quotepath=off"]).args(args).output().ok()?;
    // `diff --no-index` trả mã 1 khi hai bên khác nhau: vẫn là kết quả hợp lệ.
    matches!(out.status.code(), Some(0 | 1)).then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn valid_commit(dir: &Path, sha: &str) -> bool {
    sha.len() >= 7 && sha.chars().all(|c| c.is_ascii_hexdigit())
        && git(dir, &["cat-file", "-e", &format!("{sha}^{{commit}}")]).is_some()
}

/// Tệp chưa được git theo dõi, hiển thị như tệp mới. Tệp quá lớn hoặc vượt số lượng thì ghi vào `skipped`.
fn untracked(dir: &Path, skipped: &mut Vec<String>, count: &mut usize) -> String {
    let list = git(dir, &["ls-files", "--others", "--exclude-standard", "-z"]).unwrap_or_default();
    let mut out = String::new();
    for (i, f) in list.split('\0').filter(|f| !f.is_empty()).enumerate() {
        let size = std::fs::metadata(dir.join(f)).map(|m| m.len()).unwrap_or(u64::MAX);
        if i >= MAX_UNTRACKED || size > MAX_NEW_FILE {
            *count += 1;
            if skipped.len() < MAX_UNTRACKED { skipped.push(f.to_string()); }
            continue;
        }
        out.push_str(&git(dir, &["diff", "--no-color", "--no-ext-diff", "--no-index", "--", "/dev/null", f]).unwrap_or_default());
    }
    out
}

/// Cắt ở đầu một khối `diff --git` để phía giao diện không nhận nửa tệp.
fn cap(diff: &mut String) -> bool {
    if diff.len() <= MAX_BYTES {
        return false;
    }
    let mut end = MAX_BYTES;
    while !diff.is_char_boundary(end) {
        end -= 1;
    }
    let cut = diff[..end].rfind("\ndiff --git ").map(|i| i + 1).filter(|&i| i > 0).unwrap_or(end);
    diff.truncate(cut);
    true
}

pub fn collect(dir: &Path, scope: &str, turn_base: Option<&str>) -> DiffOut {
    let (mut skipped, mut skipped_count) = (Vec::new(), 0);
    if !dir.join(".git").exists() {
        return DiffOut { scope: "uncommitted", base: None, diff: String::new(), truncated: false, skipped, skipped_count };
    }
    let base = turn_base.filter(|b| matches!(scope, "turn" | "branch") && valid_commit(dir, b)).map(str::to_string);
    let (scope, mut diff) = if scope == "last" {
        let d = if git(dir, &["rev-parse", "-q", "--verify", "HEAD~1^{commit}"]).is_some_and(|o| !o.is_empty()) { git(dir, &["diff", "--no-color", "--no-ext-diff", "HEAD~1", "HEAD"]) } else { None };
        ("last", d.unwrap_or_default())
    } else {
        let from = base.as_deref().unwrap_or("HEAD");
        let mut d = git(dir, &["diff", "--no-color", "--no-ext-diff", from]).unwrap_or_default();
        d.push_str(&untracked(dir, &mut skipped, &mut skipped_count));
        let label = match (&base, scope) { (Some(_), "branch") => "branch", (Some(_), _) => "turn", _ => "uncommitted" };
        (label, d)
    };
    let truncated = cap(&mut diff);
    DiffOut { scope, base, diff, truncated, skipped, skipped_count }
}

pub async fn get_diff(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Query(q): Query<DiffQuery>,
) -> Result<Json<Value>, AppError> {
    let mut dir = resolve_ws_dir_state(&st, q.workspace_id.as_deref()).await;
    let scope = q.scope.unwrap_or_else(|| "uncommitted".into());
    let (turn, wt) = match q.thread_id.filter(|t| !t.is_empty()) {
        Some(t) => st.db.run(move |c| Ok((turn_end::base_head(c, &t)?, store::get(c, &t)?))).await?,
        None => (None, None),
    };
    let has_branch = wt.is_some();
    let branch = wt.as_ref().map(|w| w.branch.clone());
    let out = tokio::task::spawn_blocking(move || {
        let mut base = turn;
        if let Some(w) = wt {
            dir = PathBuf::from(&w.path);
            if scope == "branch" { base = merge_base(&dir, &w.base_ref); }
        }
        collect(&dir, &scope, base.as_deref())
    })
        .await
        .map_err(|e| AppError::Internal(format!("diff: {e}")))?;
    Ok(Json(json!({
        "scope": out.scope, "base": out.base, "diff": out.diff,
        "truncated": out.truncated, "skipped": out.skipped, "skipped_count": out.skipped_count, "has_branch": has_branch, "branch": branch,
    })))
}
