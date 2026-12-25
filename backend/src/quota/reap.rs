//! Dừng và thu dọn tiến trình dò quota, không để lại zombie `<defunct>`.

use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::process::{Child, Command};

/// Cho tiến trình dò làm trưởng nhóm riêng để dừng được cả tiến trình cháu.
pub fn own_group(cmd: &mut Command) {
    #[cfg(unix)]
    // SAFETY: setsid an toàn giữa fork và exec (async-signal-safe).
    unsafe { cmd.pre_exec(|| { libc::setsid(); Ok(()) }); }
    #[cfg(not(unix))]
    let _ = cmd;
}

/// Dừng cả nhóm (khi trưởng nhóm chưa được reap nên pgid chưa bị dùng lại), rồi chờ tiến trình con.
pub async fn kill_and_reap(child: &mut Child) {
    #[cfg(unix)]
    if let Some(pid) = child.id() {
        let pgid = -(pid as libc::pid_t);
        unsafe { libc::kill(pgid, libc::SIGTERM) };
        tokio::time::sleep(Duration::from_millis(200)).await;
        unsafe { libc::kill(pgid, libc::SIGKILL) };
    }
    let _ = child.start_kill();
    let _ = tokio::time::timeout(Duration::from_secs(2), child.wait()).await;
}

/// Chạy lệnh và lấy stdout khi thành công; quá hạn thì dừng cả nhóm rồi reap.
pub async fn capture(mut cmd: Command, limit: Duration) -> Option<Vec<u8>> {
    own_group(&mut cmd);
    let mut child = cmd.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let mut raw = Vec::new();
    let done = tokio::time::timeout(limit, async {
        stdout.read_to_end(&mut raw).await?;
        child.wait().await
    })
    .await;
    let Ok(Ok(status)) = done else {
        kill_and_reap(&mut child).await;
        return None;
    };
    status.success().then_some(raw)
}
