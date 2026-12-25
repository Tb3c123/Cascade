//! Theo dõi lượt cục bộ: đẩy tiến độ (kiêm gia hạn lease) mỗi 2 giây, nhận lệnh dừng và chốt về Host.
use super::http;
use crate::api::integrations::share::sanitize_html;
use crate::api::rooms::work::{report as capture, settle::outcome, watch::Progress};
use crate::state::AppState;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;

pub struct Link {
    pub base: String,
    pub token: String,
    pub thread_id: String,
    pub run_id: String,
    pub branch: String,
}

/// Gửi kết quả về Host, thử lại khi rớt mạng.
pub async fn report(base: &str, token: &str, body: Value) {
    let url = format!("{base}/finish");
    for wait in [0, 3, 10] {
        tokio::time::sleep(Duration::from_secs(wait)).await;
        match http::call(&url, token, Some(body.clone())).await {
            Ok((200, _)) => return,
            Ok((status, out)) if status < 500 => return tracing::warn!("Host từ chối kết quả: {}", http::host_error(status, &out)),
            Ok((status, _)) => tracing::warn!("Gửi kết quả lỗi, Host trả {status}"),
            Err(e) => tracing::warn!("Gửi kết quả lỗi: {e}"),
        }
    }
}

async fn heartbeat(st: &AppState, link: &Link, p: &Progress) {
    let body = json!({ "progress": p.names() });
    let stop = match http::call(&format!("{}/progress", link.base), &link.token, Some(body)).await {
        Ok((200, out)) => out["cancel_requested"] == true,
        // Lượt đã hết lease, bị thu hồi quyền hoặc phòng bị xóa thì dừng luôn.
        Ok((status, _)) => matches!(status, 401 | 403 | 404 | 409),
        Err(_) => false,
    };
    if stop {
        st.runs.stop(&link.thread_id, &link.run_id);
    }
}

async fn follow(st: &AppState, link: &Link, p: &mut Progress) {
    let Ok((replay, mut rx, mut finished)) = st.runs.subscribe(&link.thread_id, &link.run_id, None) else { return };
    for e in &replay {
        finished |= p.take(e);
    }
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    while !finished {
        tokio::select! {
            got = rx.recv() => match got {
                Ok(e) => finished = p.take(&e),
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            },
            _ = tick.tick() => {
                heartbeat(st, link, p).await;
                finished = st.runs.subscribe(&link.thread_id, &link.run_id, None).map_or(true, |s| s.2);
            }
        }
    }
}

pub async fn drive(st: AppState, link: Link) {
    let mut p = Progress::default();
    follow(&st, &link, &mut p).await;
    let (content, status, cwd) = outcome(&st, &link.thread_id, &link.run_id).await.unwrap_or_default();
    let status = match status.as_str() { "complete" => "completed", "cancelled" => "cancelled", _ => "failed" };
    let error = if status == "failed" { sanitize_html(p.error()) } else { String::new() };
    let summary = sanitize_html(content.split("[CASCADE_").next().unwrap_or("").trim());
    let (title, html) = capture::read(&st, &cwd, &content).await.unwrap_or_else(|e| {
        tracing::warn!("Không đọc được báo cáo: {e}");
        None
    }).unzip();
    report(&link.base, &link.token, json!({
        "status": status, "summary": summary, "branch": link.branch, "error": error,
        "artifact_title": title, "artifact_html": html,
    })).await;
}
