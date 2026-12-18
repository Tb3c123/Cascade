//! Mở một PTY và chạy tiến trình con làm trưởng phiên trên đó (chỉ dùng libc, không thêm crate).

use std::ffi::CStr;
use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};

pub struct Pty {
    pub master: File,
    pub child: Child,
}

/// Biến môi trường không đưa vào terminal.
const HIDDEN_ENV: &[&str] = &["CASCADE_MASTER_KEY"];

fn check(rc: libc::c_int) -> io::Result<libc::c_int> {
    if rc < 0 { Err(io::Error::last_os_error()) } else { Ok(rc) }
}

fn open_pair() -> io::Result<(File, File)> {
    // SAFETY: các lời gọi libc chỉ thao tác trên fd vừa mở; mỗi fd được bọc vào File ngay để tự đóng.
    unsafe {
        let m = check(libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC))?;
        let master = File::from_raw_fd(m);
        check(libc::grantpt(m))?;
        check(libc::unlockpt(m))?;
        let mut buf = [0 as libc::c_char; 128];
        if libc::ptsname_r(m, buf.as_mut_ptr(), buf.len()) != 0 {
            return Err(io::Error::last_os_error());
        }
        let name = CStr::from_ptr(buf.as_ptr());
        let s = check(libc::open(name.as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC))?;
        Ok((master, File::from_raw_fd(s)))
    }
}

pub fn set_size(fd: RawFd, cols: u16, rows: u16) {
    let ws = libc::winsize { ws_row: rows.max(2), ws_col: cols.max(10), ws_xpixel: 0, ws_ypixel: 0 };
    // SAFETY: TIOCSWINSZ chỉ đọc struct winsize hợp lệ trên fd PTY.
    unsafe { libc::ioctl(fd, libc::TIOCSWINSZ, &ws) };
}

pub fn spawn(program: &str, args: &[&str], cwd: &Path, cols: u16, rows: u16) -> io::Result<Pty> {
    let (master, slave) = open_pair()?;
    set_size(master.as_raw_fd(), cols, rows);
    let mut cmd = Command::new(program);
    cmd.args(args).env("TERM", "xterm-256color").env("COLORTERM", "truecolor");
    if cwd.is_dir() {
        cmd.current_dir(cwd);
    }
    for key in HIDDEN_ENV {
        cmd.env_remove(key);
    }
    cmd.stdin(Stdio::from(slave.try_clone()?))
        .stdout(Stdio::from(slave.try_clone()?))
        .stderr(Stdio::from(slave));
    // SAFETY: chỉ gọi setsid và ioctl (async-signal-safe) giữa fork và exec.
    unsafe {
        cmd.pre_exec(|| {
            check(libc::setsid())?;
            check(libc::ioctl(0, libc::TIOCSCTTY, 0))?;
            Ok(())
        });
    }
    let child = cmd.spawn()?;
    Ok(Pty { master, child })
}

/// Dừng cả nhóm tiến trình của phiên (tiến trình con là trưởng nhóm sau setsid).
pub fn hang_up(child: &mut Child) {
    let pgid = -(child.id() as libc::pid_t);
    // SAFETY: gửi tín hiệu tới nhóm tiến trình do chính ta tạo.
    unsafe { libc::kill(pgid, libc::SIGHUP) };
    std::thread::sleep(std::time::Duration::from_millis(300));
    unsafe { libc::kill(pgid, libc::SIGKILL) };
    let _ = child.wait();
}
