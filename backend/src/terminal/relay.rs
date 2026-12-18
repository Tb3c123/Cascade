//! Nối WebSocket với PTY: phím gõ đi vào, màn hình đi ra; tự đóng khi hết giờ hoặc hết phiên đăng nhập.

use super::session::{Claim, IDLE_SECS, MAX_SECS};
use super::{audit, pty, session, Mode};
use crate::auth::unix_now;
use crate::db::auth_repo;
use crate::state::AppState;
use axum::extract::ws::{Message, WebSocket};
use serde::Deserialize;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::path::Path;
use std::time::Duration;

pub struct Opened {
    pub claim: Claim,
    pub mode: Mode,
    pub session_hash: String,
    pub ip: String,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Deserialize)]
struct Resize {
    cols: u16,
    rows: u16,
}

fn command(mode: Mode) -> (String, Vec<&'static str>) {
    match mode {
        Mode::Login => (std::env::var("CASCADE_TERMINAL_MENU").unwrap_or_else(|_| "cascade-login-menu".into()), vec![]),
        Mode::Shell if Path::new("/bin/bash").exists() => ("/bin/bash".into(), vec!["-l"]),
        Mode::Shell => ("/bin/sh".into(), vec!["-l"]),
    }
}

pub async fn run(mut ws: WebSocket, st: AppState, o: Opened) {
    let reason = relay(&mut ws, &st, &o).await.unwrap_or_else(|e| format!("không mở được: {e}"));
    let exit = serde_json::json!({ "t": "exit", "reason": reason }).to_string();
    let _ = ws.send(Message::Text(exit)).await;
    let _ = ws.close().await;
    session::release(o.claim.id);
    audit(&st.config, "close", o.mode.as_str(), &o.ip, &reason);
    crate::cli_auth::invalidate().await;
}

async fn session_valid(st: &AppState, hash: &str) -> bool {
    let h = hash.to_string();
    let row = st.db.run(move |c| auth_repo::get_session(c, &h)).await;
    matches!(row, Ok(Some(r)) if r.expires_at > unix_now() && r.stage == "active")
}

async fn relay(ws: &mut WebSocket, st: &AppState, o: &Opened) -> io::Result<String> {
    let (prog, args) = command(o.mode);
    let pty::Pty { master, mut child } = pty::spawn(&prog, &args, &st.config.workspace_root, o.cols, o.rows)?;
    let fd = master.as_raw_fd();
    let (out_tx, mut out_rx) = tokio::sync::mpsc::channel::<Vec<u8>>(64);
    let mut reader = master.try_clone()?;
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        while let Ok(n @ 1..) = reader.read(&mut buf) {
            if out_tx.blocking_send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let (in_tx, in_rx) = std::sync::mpsc::channel::<Vec<u8>>();
    let mut writer = master.try_clone()?;
    std::thread::spawn(move || {
        while let Ok(bytes) = in_rx.recv() {
            if writer.write_all(&bytes).is_err() {
                break;
            }
        }
    });
    let started = unix_now();
    let mut last_input = started;
    let mut tick = tokio::time::interval(Duration::from_secs(15));
    let reason = loop {
        tokio::select! {
            out = out_rx.recv() => match out {
                Some(bytes) => if ws.send(Message::Binary(bytes)).await.is_err() { break "trình duyệt ngắt kết nối" },
                None => break "tiến trình đã thoát",
            },
            msg = ws.recv() => match msg {
                Some(Ok(Message::Binary(bytes))) => {
                    last_input = unix_now();
                    if in_tx.send(bytes).is_err() { break "tiến trình đã thoát" }
                }
                Some(Ok(Message::Text(text))) => {
                    if let Ok(r) = serde_json::from_str::<Resize>(&text) { pty::set_size(fd, r.cols, r.rows) }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break "người dùng đóng",
                Some(Ok(_)) => {}
            },
            _ = o.claim.stop.notified() => break "đóng từ hộp Quản lý CLI",
            _ = tick.tick() => {
                let now = unix_now();
                if now - last_input >= IDLE_SECS { break "không gõ phím 10 phút" }
                if now - started >= MAX_SECS { break "đã mở đủ 30 phút" }
                if !session_valid(st, &o.session_hash).await { break "phiên đăng nhập Cascade đã kết thúc" }
            }
        }
    };
    drop(in_tx);
    let _ = tokio::task::spawn_blocking(move || pty::hang_up(&mut child)).await;
    drop(master);
    Ok(reason.to_string())
}
