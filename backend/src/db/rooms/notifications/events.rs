//! Biến sự kiện (tin phòng, lượt AI kết thúc) thành mục thông báo.
use super::{record, Notification};
use crate::db::rooms::err;
use crate::db::rooms::work::{runs::Run, Issue};
use crate::error::AppError;
use rusqlite::{Connection, OptionalExtension};

/// Tin của máy khác cần báo cho máy này.
pub struct Chat {
    pub host_url: String,
    pub room_id: String,
    pub channel_id: String,
    /// Tên kênh (hoặc tên phòng nếu Host cũ không gửi); giao diện tách `# …` cuối tiêu đề để gộp.
    pub channel_name: String,
    pub message_id: String,
    pub sender_name: String,
    pub body: String,
    pub from_ai: bool,
    /// `@ping` đích danh máy này.
    pub pings_me: bool,
    /// Rep một tin do máy này gửi.
    pub replies_me: bool,
}

pub fn chat(c: &Connection, m: Chat) -> Result<(), AppError> {
    let who = if m.from_ai { format!("AI của {}", m.sender_name) } else { m.sender_name };
    let (kind, title) = if m.pings_me {
        ("ping", format!("@ping từ {who}"))
    } else if m.replies_me {
        ("reply", format!("{who} trả lời bạn"))
    } else {
        ("message", format!("Tin mới từ {who}"))
    };
    let title = format!("{title} ở # {}", m.channel_name.trim_start_matches('#').trim());
    record(c, &Notification {
        dedupe_key: format!("msg:{}:{}:{}", m.host_url, m.room_id, m.message_id),
        kind: kind.into(), title,
        body: if m.body.is_empty() { "[Ảnh đính kèm]".into() } else { m.body },
        host_url: m.host_url, room_id: m.room_id, channel_id: m.channel_id, message_id: m.message_id,
        ..Notification::default()
    })
}

/// Lượt chat trên máy này kết thúc; `cancelled` là người dùng tự dừng nên không báo.
pub fn run_end(c: &Connection, thread_id: &str, message_id: &str, status: &str) -> Result<(), AppError> {
    // Lượt tự động tự báo "Kế hoạch chờ duyệt" hoặc lỗi, không báo chuông hai lần.
    let auto = "SELECT EXISTS (SELECT 1 FROM team_ai_ledger WHERE thread_id = ?1 AND state = 'running')";
    if c.query_row(auto, [thread_id], |r| r.get(0)).map_err(err)? {
        return Ok(());
    }
    let (kind, title) = match status {
        "complete" => ("run_done", "AI hoàn tất"),
        "failed" => ("run_failed", "AI gặp lỗi"),
        _ => return Ok(()),
    };
    let sql = "SELECT title FROM threads WHERE id = ?1";
    let body: Option<String> = c.query_row(sql, [thread_id], |r| r.get(0)).optional().map_err(err)?;
    record(c, &Notification {
        dedupe_key: format!("run:{message_id}"), kind: kind.into(), title: title.into(),
        body: body.unwrap_or_default(), thread_id: thread_id.into(), message_id: message_id.into(),
        ..Notification::default()
    })
}

/// Lượt tự động khi đi vắng kết thúc; mỗi tin báo một lần.
pub fn auto_plan(c: &Connection, thread_id: &str, msg_id: &str, failed: bool, body: &str) -> Result<(), AppError> {
    let (kind, title) = if failed { ("run_failed", "Lượt tự động gặp lỗi") } else { ("run_done", "Kế hoạch chờ duyệt") };
    record(c, &Notification {
        dedupe_key: format!("plan:{msg_id}"), kind: kind.into(), title: title.into(),
        body: body.into(), thread_id: thread_id.into(), message_id: msg_id.into(),
        ..Notification::default()
    })
}

/// Trên Host: Agent của máy khác vừa chốt một lượt.
pub fn agent_run(c: &Connection, run: &Run, issue: &Issue, owner: &str) -> Result<(), AppError> {
    let (kind, verb) = match run.status.as_str() {
        "completed" => ("run_done", "hoàn tất"),
        "failed" => ("run_failed", "gặp lỗi ở"),
        _ => return Ok(()),
    };
    record(c, &Notification {
        dedupe_key: format!("agent:{}", run.id), kind: kind.into(),
        title: format!("AI của {owner} {verb} {}", issue.code), body: issue.title.clone(),
        room_id: run.room_id.clone(), channel_id: issue.channel_id.clone(), issue_id: run.issue_id.clone(),
        ..Notification::default()
    })
}
