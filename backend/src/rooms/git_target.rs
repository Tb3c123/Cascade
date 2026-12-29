//! Git Target của phòng: làm sạch dữ liệu (cả hai phía đều không tin nhau) và chỉ dẫn chèn vào prompt.
use crate::db::rooms::work::peer::content_hash_v2;
use crate::db::rooms::Room;
use crate::error::AppError;
use crate::state::AppState;
use crate::worktree::git;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GitTarget {
    pub git_repo_url: String,
    pub git_base_branch: String,
    pub git_push_mode: String,
}

impl GitTarget {
    pub fn of(room: &Room) -> Self {
        Self {
            git_repo_url: room.git_repo_url.clone(), git_base_branch: room.git_base_branch.clone(),
            git_push_mode: room.git_push_mode.clone(),
        }
    }

    /// `content_hash` v2 của một Issue (`issue`) hoặc `@ping` (`ping`) kèm Git Target này.
    /// `project_id` rỗng = Git của phòng (giữ nguyên giá trị như 0.29).
    pub fn content_hash(&self, kind: &str, room_id: &str, id: &str, title: &str, body: &str, project_id: &str) -> String {
        content_hash_v2(kind, room_id, id, title, body, project_id, &self.git_repo_url, &self.git_base_branch, &self.git_push_mode)
    }

    /// Chỉ chế độ `local` mới được phép không có kho.
    pub fn has_required_repo(&self) -> bool {
        self.git_push_mode == "local" || clean_url(&self.git_repo_url).is_some()
    }
}

/// Phần giao diện đã hiển thị cho người dùng. Máy này tự băm, không nhận hash từ trình duyệt.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Seen {
    pub title: String,
    #[serde(alias = "description")]
    pub body: String,
    pub git: GitTarget,
    pub project_id: String,
}

impl Seen {
    pub fn content_hash(&self, kind: &str, room_id: &str, id: &str) -> String {
        self.git.content_hash(kind, room_id, id, &self.title, &self.body, &self.project_id)
    }
}

/// Chỉ nhận URL từ xa; bỏ `user:token@` của http(s) để không lộ bí mật cho thành viên.
pub fn clean_url(raw: &str) -> Option<String> {
    let url = raw.trim();
    if url.len() > 500 || url.starts_with('-') || url.chars().any(|c| c.is_whitespace() || c.is_control() || "\"'`\\".contains(c)) {
        return None;
    }
    for scheme in ["https://", "http://"] {
        if let Some(rest) = url.strip_prefix(scheme) {
            let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
            let host = host.rsplit('@').next().unwrap_or("");
            let path = path.split(['?', '#']).next().unwrap_or("");
            return (!host.is_empty()).then(|| format!("{scheme}{host}/{path}"));
        }
    }
    (url.starts_with("ssh://") || url.starts_with("git://") || (url.starts_with("git@") && url.contains(':'))).then(|| url.to_string())
}

pub fn valid_branch(name: &str) -> bool {
    !name.is_empty() && name.len() <= 100 && !name.starts_with(['-', '/']) && !name.contains("..")
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "._/-".contains(c))
}

/// Điểm tách worktree Teams: `origin/<nhánh gốc>` (rỗng = `main`); `None` thì tách từ `HEAD`.
pub fn start_point(repo: &std::path::Path, base: &str) -> Option<String> {
    let base = if base.is_empty() { "main" } else { base };
    valid_branch(base).then(|| git::remote_start(repo, base)).flatten()
}

/// `host/đường-dẫn` để so hai cách viết (ssh, https) của cùng một kho.
pub(crate) fn repo_key(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let rest = rest.rsplit_once('@').map_or(rest, |(_, r)| r).replacen(':', "/", 1);
    rest.trim_end_matches('/').trim_end_matches(".git").to_ascii_lowercase()
}

/// Thư mục của dự án cục bộ, nếu là kho git.
async fn repo_dir(st: &AppState, workspace_id: Option<&str>) -> Result<Option<PathBuf>, AppError> {
    let Some(ws) = workspace_id.filter(|w| !w.is_empty() && *w != "sandbox" && *w != "__root__") else { return Ok(None) };
    let linked = st.db.run(crate::storage::linked_ws::list).await?;
    let (_, cwd) = crate::workspace::resolve_workspace_cwd_with_linked(&st.config, &linked, Some(ws), "team")?;
    Ok(cwd.join(".git").exists().then_some(cwd))
}

/// `origin` của dự án, đã làm sạch; rỗng nếu không dò được.
pub async fn local_origin(st: &AppState, workspace_id: Option<&str>) -> String {
    let Ok(Some(dir)) = repo_dir(st, workspace_id).await else { return String::new() };
    let found = tokio::task::spawn_blocking(move || git::run(&dir, &["remote", "get-url", "origin"])).await;
    found.ok().and_then(Result::ok).and_then(|u| clean_url(&u)).unwrap_or_default()
}

/// 6 ký tự hex sau `rm_`: hai phòng có cùng mã Issue vẫn ra hai nhánh khác nhau.
fn room_tag(room_id: &str) -> String {
    let id = room_id.strip_prefix("rm_").unwrap_or(room_id);
    id.chars().filter(char::is_ascii_alphanumeric).take(6).collect::<String>().to_ascii_lowercase()
}

/// Chỉ dẫn commit/push. Chỉ đẩy lên `origin` cục bộ khi nó đúng là kho của phòng.
pub fn directive(target: &GitTarget, room_id: &str, code: &str, origin: &str) -> String {
    let base = if valid_branch(&target.git_base_branch) { target.git_base_branch.as_str() } else { "main" };
    let repo = clean_url(&target.git_repo_url).unwrap_or_default();
    let branch = format!("teams/{}-{}", room_tag(room_id), code.to_ascii_lowercase());
    let mismatch = !repo.is_empty() && repo_key(&repo) != repo_key(origin);
    let step = match target.git_push_mode.as_str() {
        _ if mismatch => "KHÔNG push: `origin` của dự án trên máy này không trùng kho của phòng. Chỉ commit cục bộ và báo lại điều đó.".to_string(),
        "local" => "Chỉ commit cục bộ, KHÔNG push.".to_string(),
        _ if !target.has_required_repo() => "KHÔNG push: chưa cấu hình kho Git. Chỉ commit cục bộ và báo lại điều đó.".to_string(),
        "pr" => format!("Push nhánh `{branch}` lên `origin` rồi tạo Pull Request vào `{base}` và ghi link PR."),
        _ => format!("Push nhánh `{branch}` lên `origin`."),
    };
    format!(
        "\n\n## Git của phòng\n- Kho: {}\n- Tách nhánh `{branch}` từ `{base}`, commit thay đổi trên nhánh đó.\n- {step}\n\
         - Không force push, không push thẳng `{base}`. Báo tên nhánh, commit và lỗi push (nếu có).",
        if repo.is_empty() { "(chưa cấu hình)" } else { &repo }
    )
}

/// `(nhánh hiện tại, commit HEAD)`; rỗng nếu không phải kho git.
pub async fn head(cwd: &str) -> (String, String) {
    let dir = PathBuf::from(cwd);
    tokio::task::spawn_blocking(move || {
        if cwd_missing(&dir) { return Default::default(); }
        let get = |args: &[&str]| git::run(&dir, args).unwrap_or_default();
        (get(&["branch", "--show-current"]), get(&["rev-parse", "--short=12", "HEAD"]))
    })
    .await
    .unwrap_or_default()
}

fn cwd_missing(dir: &std::path::Path) -> bool {
    dir.as_os_str().is_empty() || !dir.join(".git").exists()
}
