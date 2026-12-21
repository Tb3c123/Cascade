//! Nhánh Git đang mở của workspace, đọc thẳng từ `.git/HEAD` nên không phải gọi `git`.
use super::OverviewQuery;
use crate::api::integrations::stitch::resolve_ws_dir_state;
use crate::auth::middleware::AuthSession;
use crate::state::AppState;
use axum::{extract::{Query, State}, Json};
use serde_json::{json, Value};
use std::{fs, path::Path};

/// Tên nhánh, hoặc 7 ký tự đầu của commit khi HEAD không nằm trên nhánh nào.
pub fn current_branch(dir: &Path) -> Option<String> {
    let mut git = dir.join(".git");
    if git.is_file() {
        // Worktree và submodule: `.git` là tệp ghi "gitdir: <đường dẫn>".
        let target = fs::read_to_string(&git).ok()?.trim().strip_prefix("gitdir:")?.trim().to_string();
        git = dir.join(target);
    }
    let head = fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    match head.strip_prefix("ref: refs/heads/") {
        Some(name) => Some(name.to_string()),
        None => head.get(..7).filter(|s| s.bytes().all(|b| b.is_ascii_hexdigit())).map(String::from),
    }
}

pub async fn get_branch(State(st): State<AppState>, AuthSession(_): AuthSession, Query(q): Query<OverviewQuery>) -> Json<Value> {
    let ws = q.workspace_id.as_deref().filter(|w| !w.is_empty());
    let branch = match ws { Some(w) => current_branch(&resolve_ws_dir_state(&st, Some(w)).await), None => None };
    Json(json!({ "branch": branch }))
}

#[cfg(test)]
mod tests {
    use super::current_branch;
    use std::fs;

    #[test]
    fn reads_branch_detached_head_and_worktree() {
        let root = std::env::temp_dir().join(format!("cascade-branch-{}", std::process::id()));
        let (repo, tree) = (root.join("repo"), root.join("tree"));
        fs::create_dir_all(repo.join(".git/worktrees/t")).unwrap();
        fs::create_dir_all(&tree).unwrap();
        assert_eq!(current_branch(&repo), None);
        fs::write(repo.join(".git/HEAD"), "ref: refs/heads/feat/ten-nhanh\n").unwrap();
        assert_eq!(current_branch(&repo).as_deref(), Some("feat/ten-nhanh"));
        fs::write(repo.join(".git/HEAD"), "0d12904aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n").unwrap();
        assert_eq!(current_branch(&repo).as_deref(), Some("0d12904"));
        fs::write(repo.join(".git/worktrees/t/HEAD"), "ref: refs/heads/phu\n").unwrap();
        fs::write(tree.join(".git"), "gitdir: ../repo/.git/worktrees/t\n").unwrap();
        assert_eq!(current_branch(&tree).as_deref(), Some("phu"));
        let _ = fs::remove_dir_all(root);
    }
}
