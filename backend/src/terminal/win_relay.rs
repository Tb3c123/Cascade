//! ConPTY relay trên Windows dùng `portable-pty` (chỉ biên dịch với `#[cfg(windows)]`).

use super::session::{Claim, IDLE_SECS, MAX_SECS};
use super::{audit, session, Mode};
use crate::auth::unix_now;
use crate::db::auth_repo;
use crate::state::AppState;
use axum::extract::ws::{Message, WebSocket};
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use serde::Deserialize;
use std::io::{self, Read, Write};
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
struct Resize { cols: u16, rows: u16 }

fn shell_cmd(mode: Mode) -> (String, Vec<&'static str>) {
    match mode {
        Mode::Login => ("powershell.exe".into(), vec!["-NoLogo"]),
        Mode::Shell => ("powershell.exe".into(), vec!["-NoLogo"]),
    }
}

pub async fn run(mut ws: WebSocket, st: AppState, o: Opened) {
    let reason = relay(&mut ws, &st, &o).await.unwrap_or_else(|e| format!("không mở được ConPTY: {e}"));
    let _ = ws.send(Message::Text(serde_json::json!({ "t": "exit", "reason": reason }).to_string())).await;
    let _ = ws.close().await;
    session::release(o.claim.id);
    audit(&st.config, "close", o.mode.as_str(), &o.ip, &reason);
    crate::cli_auth::invalidate().await;
}

async fn session_valid(st: &AppState, hash: &str) -> bool {
    let h = hash.to_string();
    matches!(st.db.run(move |c| auth_repo::get_session(c, &h)).await, Ok(Some(r)) if r.expires_at > unix_now() && r.stage == "active")
}

async fn relay(ws: &mut WebSocket, st: &AppState, o: &Opened) -> io::Result<String> {
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize { rows: o.rows.max(2), cols: o.cols.max(10), pixel_width: 0, pixel_height: 0 })
        .map_err(|e| io::Error::other(e.to_string()))?;
    let (prog, args) = shell_cmd(o.mode);
    let mut cmd = CommandBuilder::new(prog);
    cmd.args(args);
    if st.config.workspace_root.is_dir() { cmd.cwd(&st.config.workspace_root); }
    cmd.env_remove("CASCADE_MASTER_KEY");
    let mut child = pair.slave.spawn_command(cmd).map_err(|e| io::Error::other(e.to_string()))?;
    let mut reader = pair.master.try_clone_reader().map_err(|e| io::Error::other(e.to_string()))?;
    let mut writer = pair.master.take_writer().map_err(|e| io::Error::other(e.to_string()))?;
    let (out_tx, mut out_rx) = tokio::sync::mpsc::channel::<Vec<u8>>(64);
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        while let Ok(n @ 1..) = reader.read(&mut buf) {
            if out_tx.blocking_send(buf[..n].to_vec()).is_err() { break; }
        }
    });
    let (in_tx, in_rx) = std::sync::mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        while let Ok(data) = in_rx.recv() { if writer.write_all(&data).is_err() { break; } }
    });
    let started = tokio::time::Instant::now();
    let mut last_input = started;
    let mut tick = tokio::time::interval(Duration::from_secs(5));
    let reason = loop {
        tokio::select! {
            chunk = out_rx.recv() => match chunk {
                Some(data) => if ws.send(Message::Binary(data)).await.is_err() { break "đã đóng trình duyệt"; },
                None => break "tiến trình đã thoát",
            },
            msg = ws.recv() => match msg {
                Some(Ok(Message::Binary(b))) => { last_input = tokio::time::Instant::now(); let _ = in_tx.send(b); }
                Some(Ok(Message::Text(t))) => {
                    if let Ok(r) = serde_json::from_str::<Resize>(&t) {
                        let _ = pair.master.resize(PtySize { rows: r.rows.max(2), cols: r.cols.max(10), pixel_width: 0, pixel_height: 0 });
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break "đã đóng kết nối",
                _ => {}
            },
            _ = tick.tick() => {
                if started.elapsed() >= Duration::from_secs(MAX_SECS) { break "hết thời gian tối đa"; }
                if last_input.elapsed() >= Duration::from_secs(IDLE_SECS) { break "không thao tác"; }
                if !session_valid(st, &o.session_hash).await { break "hết phiên đăng nhập"; }
            }
        }
    };
    let _ = child.kill();
    Ok(reason.into())
}
