//! Theo dõi lượt cục bộ: đẩy tiến độ (kiêm gia hạn lease) mỗi 2 giây, nhận lệnh dừng và chốt về Host.
use super::http;
use super::job::Started;
use crate::api::integrations::share::sanitize_html;
use crate::api::rooms::work::{report as capture, settle::outcome, watch::Progress};
use crate::rooms::git_target::head;
use crate::state::AppState;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;

pub struct Link {
    /// Địa chỉ lượt chạy trên Host; rỗng nếu lượt không gắn với Run nào (`@ping`).
    pub base: String,
    pub token: String,
    pub run: Started,
}

/// Kết quả lượt chạy để báo vào kênh chung.
#[derive(Default)]
pub struct Done {
    pub completed: bool,
    pub summary: String,
    pub branch: String,
    /// Rỗng nếu lượt không tạo commit mới.
    pub commit_sha: String,
}

/// Gửi cho Host, thử lại khi rớt mạng; trả `true` nếu Host đã nhận.
pub async fn deliver(url: &str, token: &str, body: Value) -> bool {
    for wait in [0, 3, 10] {
        tokio::time::sleep(Duration::from_secs(wait)).await;
        match http::call(url, token, Some(body.clone())).await {
            Ok((200 | 201, _)) => return true,
            Ok((status, out)) if status < 500 => {
                tracing::warn!("Host từ chối kết quả: {}", http::host_error(status, &out));
                return false;
            }
            Ok((status, _)) => tracing::warn!("Gửi kết quả lỗi, Host trả {status}"),
            Err(e) => tracing::warn!("Gửi kết quả lỗi: {e}"),
        }
    }
    false
}

pub async fn report(base: &str, token: &str, body: Value) -> bool {
    deliver(&format!("{base}/finish"), token, body).await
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
        st.runs.stop(&link.run.thread_id, &link.run.run_id);
    }
}

async fn follow(st: &AppState, link: &Link, p: &mut Progress) {
    let Ok((replay, mut rx, mut finished)) = st.runs.subscribe(&link.run.thread_id, &link.run.run_id, None) else { return };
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
                if !link.base.is_empty() { heartbeat(st, link, p).await; }
                finished = st.runs.subscribe(&link.run.thread_id, &link.run.run_id, None).map_or(true, |s| s.2);
            }
        }
    }
}

pub async fn drive(st: AppState, link: Link) -> Done {
    let mut p = Progress::default();
    follow(&st, &link, &mut p).await;
    let (content, status, cwd) = outcome(&st, &link.run.thread_id, &link.run.run_id).await.unwrap_or_default();
    let status = match status.as_str() { "complete" => "completed", "cancelled" => "cancelled", _ => "failed" };
    let error = if status == "failed" { sanitize_html(p.error()) } else { String::new() };
    let summary = sanitize_html(content.split("[CASCADE_").next().unwrap_or("").trim());
    let (now_branch, now_head) = head(&cwd).await;
    let mut done = Done {
        completed: status == "completed",
        summary: if error.is_empty() { summary.clone() } else { error.clone() },
        branch: if now_branch.is_empty() { link.run.branch.clone() } else { now_branch },
        commit_sha: if now_head == link.run.start_head { String::new() } else { now_head },
    };
    if !link.base.is_empty() {
        let (title, html) = capture::read(&st, &cwd, &content).await.unwrap_or_else(|e| {
            tracing::warn!("Không đọc được báo cáo: {e}");
            None
        }).unzip();
        let accepted = report(&link.base, &link.token, json!({
            "status": status, "summary": summary, "branch": done.branch, "error": error,
            "artifact_title": title, "artifact_html": html,
        })).await;
        if !accepted {
            done.completed = false;
            done.summary = "Máy chủ không nhận kết quả của lượt này (có thể đã hết hạn kết nối).".into();
        }
    }
    done
}

/// Một dòng báo kết quả cho kênh chung.
pub fn headline(subject: &str, done: &Done) -> String {
    let state = if done.completed { "đã làm xong" } else { "chưa làm xong" };
    let first: String = done.summary.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(300).collect();
    let mut out = format!("{subject} {state}: {first}");
    if !done.branch.is_empty() { out.push_str(&format!(" · nhánh {}", done.branch)); }
    if !done.commit_sha.is_empty() { out.push_str(&format!(" · commit {}", done.commit_sha)); }
    out
}
