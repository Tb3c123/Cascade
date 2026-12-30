//! Dừng cả cây tiến trình của một CLI, gồm cháu đã tự `setsid` ra nhóm riêng (vd `chromium --headless`).
use std::time::Duration;

/// Thời gian cho tiến trình tự dọn trước khi bị SIGKILL.
pub(super) const GRACE: Duration = Duration::from_millis(1500);

#[cfg(unix)]
mod tree {
    use std::collections::HashSet;

    /// Kèm giờ khởi động để không giết nhầm tiến trình khác đã nhận lại số PID.
    #[derive(Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Proc { pub pid: libc::pid_t, start: u64 }

    struct Stat { ppid: libc::pid_t, session: libc::pid_t, start: u64 }

    /// Tên tiến trình có thể chứa dấu cách và ngoặc nên đọc từ dấu `)` cuối cùng.
    fn stat(pid: libc::pid_t) -> Option<Stat> {
        let raw = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let f: Vec<&str> = raw.rsplit_once(')')?.1.split_whitespace().collect();
        Some(Stat { ppid: f.get(1)?.parse().ok()?, session: f.get(3)?.parse().ok()?, start: f.get(19)?.parse().ok()? })
    }

    /// Các gốc và mọi con cháu: theo cha, và theo session (con mồ côi đổi cha nhưng vẫn giữ session).
    /// Máy không có `/proc` thì trả rỗng, khi đó chỉ còn cách dừng theo nhóm.
    pub fn collect(roots: &[libc::pid_t]) -> HashSet<Proc> {
        let table: Vec<(libc::pid_t, Stat)> = std::fs::read_dir("/proc").into_iter().flatten().flatten()
            .filter_map(|e| e.file_name().to_str()?.parse().ok()).filter_map(|pid| Some((pid, stat(pid)?))).collect();
        let mut pids: HashSet<libc::pid_t> = roots.iter().copied().filter(|p| *p > 1).collect();
        loop {
            let more: Vec<_> = table.iter().filter(|(pid, s)| !pids.contains(pid) && (pids.contains(&s.ppid) || pids.contains(&s.session)))
                .map(|(pid, _)| *pid).collect();
            if more.is_empty() { break; }
            pids.extend(more);
        }
        table.iter().filter(|(pid, _)| pids.contains(pid)).map(|(pid, s)| Proc { pid: *pid, start: s.start }).collect()
    }

    impl Proc {
        pub fn alive(&self) -> bool { stat(self.pid).is_some_and(|s| s.start == self.start) }
    }

    pub fn signal(group: libc::pid_t, procs: &HashSet<Proc>, sig: libc::c_int) {
        // SAFETY: `kill` chỉ gửi tín hiệu; PID đã kiểm giờ khởi động ngay trước đó.
        unsafe { libc::kill(-group, sig); }
        for p in procs.iter().filter(|p| p.alive()) { unsafe { libc::kill(p.pid, sig); } }
    }
}

/// SIGTERM ngay cho cả cây, 1,5 giây sau SIGKILL phần còn sống (kể cả tiến trình vừa sinh thêm trong lúc chờ).
pub(crate) fn spawn_kill_group(pid: u32) {
    #[cfg(unix)]
    {
        let root = pid as libc::pid_t;
        // Chụp trước khi gửi tín hiệu: cha chết rồi thì không còn lần ra cháu.
        let mut seen = tree::collect(&[root]);
        tree::signal(root, &seen, libc::SIGTERM);
        tokio::spawn(async move {
            tokio::time::sleep(GRACE).await;
            let alive: Vec<_> = seen.iter().filter(|p| p.alive()).map(|p| p.pid).collect();
            seen.extend(tree::collect(&alive));
            tree::signal(root, &seen, libc::SIGKILL);
        });
    }
    #[cfg(windows)]
    tokio::spawn(async move { let _ = tokio::process::Command::new("taskkill").args(["/F", "/T", "/PID", &pid.to_string()]).output().await; });
}
