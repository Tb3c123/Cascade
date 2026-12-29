//! Tệp `--mcp-config` tạm của một lượt claude: tên riêng theo lượt, quyền 600, tự xóa khi xong.

use std::path::{Path, PathBuf};

/// Removes the temporary MCP config file when the run ends.
pub struct McpTempGuard(pub(super) Option<PathBuf>);

impl Drop for McpTempGuard {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Chỉ giữ ký tự an toàn cho tên tệp, không cho thoát khỏi thư mục tạm.
fn safe(id: &str) -> String {
    id.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).take(80).collect()
}

/// Có `run_id` trong tên: hai tiến trình cùng thread (chat và đo `/context`) không xóa tệp của nhau.
pub(super) fn mcp_path(thread_id: &str, run_id: &str) -> PathBuf {
    std::env::temp_dir().join(format!("cascade-mcp-{}-{}.json", safe(thread_id), safe(run_id)))
}

/// Tệp cấu hình tạm chứa khóa: chỉ chủ tiến trình đọc được.
pub(super) fn write_private(path: &Path, body: &str) -> std::io::Result<()> {
    use std::io::Write;
    #[cfg(unix)]
    use std::os::unix::fs::OpenOptionsExt;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    o.mode(0o600);
    o.open(path)?.write_all(body.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_of_one_thread_never_remove_each_others_file() {
        let (chat, probe) = (mcp_path("t1", "run_a"), mcp_path("t1", "ctx_b"));
        assert_ne!(chat, probe);
        write_private(&chat, "chat").unwrap();
        write_private(&probe, "đo").unwrap();
        drop(McpTempGuard(Some(probe.clone())));
        assert!(!probe.exists() && chat.exists());
        drop(McpTempGuard(Some(chat.clone())));
        assert!(!chat.exists());
    }

    #[test]
    fn unsafe_characters_are_dropped() {
        let path = mcp_path("../../etc", "run/../x y");
        assert_eq!(path.parent(), Some(std::env::temp_dir().as_path()));
        assert_eq!(path.file_name().unwrap(), "cascade-mcp-etc-runxy.json");
    }
}
