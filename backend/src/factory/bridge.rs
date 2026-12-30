//! Cầu nối `delegate_to_cli` → Factory: tự mở và đóng bước của dây chuyền đang mở trên Thread gọi.
use super::{db_err, emit, repo, state, FactorySnapshot};
use crate::auth::{random_hex, unix_now};
use crate::error::AppError;
use crate::roles::worker;
use crate::session::visible::visible;
use crate::state::AppState;
use rusqlite::{params, Connection};

const SUMMARY_CHARS: usize = 400;

/// Bước vừa mở cho một worker.
#[derive(Clone, Debug)]
pub struct Opened {
    pub session_id: String,
    pub step_id: String,
    pub stage: String,
}

/// Gộp khoảng trắng rồi cắt theo số ký tự.
fn clip(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(SUMMARY_CHARS).collect()
}

/// Ai giao việc gì: `thread_id` là Thread của Lead, `ws` để tra vai trong `roles.json`.
pub struct Assign<'a> {
    pub thread_id: &'a str,
    pub ws: &'a str,
    pub role: &'a str,
    pub cli: &'a str,
    pub prompt: &'a str,
    pub worker_id: &'a str,
    pub message_id: &'a str,
}

/// `None` = Thread không có phiên đang mở, giao việc như thường. Cổng chặn thì trả 409.
pub async fn open(st: &AppState, a: Assign<'_>) -> Result<Option<Opened>, AppError> {
    if a.thread_id.is_empty() {
        return Ok(None);
    }
    let mut item = worker::load(st, a.ws, a.role).await;
    // `dev-qa` không phải id nhưng `qa` là bí danh: thiếu bước này thì QC bị tính là Dev.
    if let (None, Some(short)) = (&item, a.role.strip_prefix("dev-")) {
        item = worker::load(st, a.ws, short).await;
    }
    let (role, stage, permission) = match item {
        Some(r) => (r.id, r.def.stage, r.def.permission),
        None => (a.role.to_string(), "dev".into(), "write".into()),
    };
    let cli = if a.cli == "auto" { String::new() } else { a.cli.to_string() };
    // QC để trống tóm tắt: Lead ghi danh sách lỗi, không để lời giao việc làm lệch phép so lỗi lặp.
    let summary = if stage == "qc" { String::new() } else { clip(a.prompt.lines().find(|l| !l.trim().is_empty()).unwrap_or("")) };
    let (tid, wid, mid) = (a.thread_id.to_string(), a.worker_id.to_string(), a.message_id.to_string());
    let done = st.db.run(move |conn| {
        let Some(snap) = repo::get_latest(conn, &tid)? else { return Ok(None) };
        if matches!(snap.status.as_str(), "done" | "cancelled") { return Ok(None) }
        let round = state::next_round(&snap, &stage);
        state::guard(&snap, None, &stage, round, "running")?;
        let step_id = format!("step_{}", random_hex::<8>()?);
        let (seq, now) = (snap.steps.last().map_or(1, |s| s.seq + 1), unix_now());
        conn.execute(
            "INSERT INTO crew_steps (id, session_id, seq, round_no, stage, role, cli, permission, worker_id, message_id,
               status, defects, summary, started_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'running', 0, ?11, ?12)",
            params![step_id, snap.session_id, seq, round, stage, role, cli, permission, wid, mid, summary, now],
        ).map_err(db_err)?;
        bump(conn, &snap.session_id, now)?;
        let opened = Opened { session_id: snap.session_id.clone(), step_id, stage };
        Ok(Some((opened, repo::get(conn, &snap.session_id)?)))
    }).await?;
    Ok(done.map(|(opened, snap)| {
        emit::publish(st, &snap);
        opened
    }))
}

fn bump(conn: &Connection, session_id: &str, now: i64) -> Result<(), AppError> {
    conn.execute("UPDATE crew_sessions SET rev = rev + 1, updated_at = ?2 WHERE id = ?1", params![session_id, now])
        .map(|_| ()).map_err(db_err)
}

/// Worker đã dừng: đóng bước còn `running`. Bước QC giữ nguyên để Lead báo số lỗi qua `factory_step`.
pub async fn close(st: &AppState, step: &Opened, status: &str, cli: Option<String>, text: &str) {
    let (step, status, summary) = (step.clone(), status.to_string(), clip(&visible(text)));
    let closed = st.db.run(move |conn| {
        let now = unix_now();
        let qc = step.stage == "qc";
        let changed = conn.execute(
            "UPDATE crew_steps SET cli = COALESCE(?2, cli), status = CASE WHEN ?3 THEN status ELSE ?4 END,
               summary = CASE WHEN ?3 OR ?5 = '' THEN summary ELSE ?5 END, ended_at = CASE WHEN ?3 THEN ended_at ELSE ?6 END
             WHERE id = ?1 AND status = 'running'",
            params![step.step_id, cli, qc, status, summary, now],
        ).map_err(db_err)?;
        if changed == 0 { return Ok(None) }
        bump(conn, &step.session_id, now)?;
        repo::get(conn, &step.session_id).map(Some)
    }).await;
    publish(st, closed);
}

/// Hết lượt của Lead: không còn ai nhận kết quả, mọi bước `running` thành `interrupted`.
pub async fn interrupt_thread(st: &AppState, thread_id: &str) {
    let tid = thread_id.to_string();
    let done = st.db.run(move |conn| {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT s.id FROM crew_sessions s JOIN crew_steps p ON p.session_id = s.id
             WHERE s.thread_id = ?1 AND s.mode = 'factory' AND p.status = 'running'",
        ).map_err(db_err)?;
        let ids = stmt.query_map(params![tid], |r| r.get::<_, String>(0)).map_err(db_err)?
            .collect::<rusqlite::Result<Vec<_>>>().map_err(db_err)?;
        let now = unix_now();
        let mut out: Vec<FactorySnapshot> = Vec::new();
        for id in ids {
            conn.execute("UPDATE crew_steps SET status = 'interrupted', ended_at = ?2 WHERE session_id = ?1 AND status = 'running'",
                params![id, now]).map_err(db_err)?;
            bump(conn, &id, now)?;
            out.push(repo::get(conn, &id)?);
        }
        Ok(out)
    }).await;
    match done {
        Ok(snaps) => snaps.iter().for_each(|s| emit::publish(st, s)),
        Err(e) => tracing::warn!("Không đóng được bước Factory dở: {e}"),
    }
}

fn publish(st: &AppState, snap: Result<Option<FactorySnapshot>, AppError>) {
    match snap {
        Ok(Some(snap)) => emit::publish(st, &snap),
        Ok(None) => {}
        Err(e) => tracing::warn!("Không đóng được bước Factory: {e}"),
    }
}
