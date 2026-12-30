//! Chuyển tín hiệu của tiến trình CLI sang kênh SSE, và lưu mã phiên ngay khi nhận.

use super::{rotate::Rotation, store};
use crate::auth::unix_now;
use crate::db::{lifecycle_repo, Db};
use crate::history::segments;
use crate::runner::process::StreamSignal;
use crate::runner::stream::RunChannel;
use crate::skills::record::{save, Owner};
use serde_json::json;
use std::sync::Arc;
use tokio::sync::mpsc;

/// `seq`: tin cuối phiên này chắc chắn đã nhận (tin của người dùng). Câu trả lời chỉ tính khi lượt xong,
/// vì nửa chừng có thể đổi sang CLI khác.
/// `fresh`: lượt không kèm mã phiên cũ, mã nhận về là phiên Cascade vừa mở.
/// `rotated`: Cascade chủ động bỏ phiên cũ ở lượt này.
pub struct Turn { pub thread_id: String, pub cli: String, pub seq: i64, pub fresh: bool, pub rotated: Option<Rotation> }

pub async fn bind(db: &Db, turn: &Turn, native_id: String) {
    let (tid, cli, seq, fresh) = (turn.thread_id.clone(), turn.cli.clone(), turn.seq, turn.fresh);
    let rotated = turn.rotated.clone().filter(|r| r.old_native_id != native_id);
    let _ = db.run(move |conn| {
        if fresh { lifecycle_repo::record_new(conn, &cli, &native_id, &tid, None)?; }
        store::bind(conn, &tid, &cli, &native_id, seq, unix_now())?;
        match rotated {
            Some(r) => segments::note_rotation(conn, &tid, &cli, (&r.old_native_id, &native_id), seq, r.reason, unix_now()),
            None => segments::note_session(conn, &tid, &cli, &native_id, seq, fresh, unix_now()),
        }
    }).await;
}

pub fn spawn(
    mut rx: mpsc::UnboundedReceiver<StreamSignal>, ch: Arc<RunChannel>, db: Db, turn: Turn, rid: String, mid: String,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let cli = turn.cli.clone();
        while let Some(sig) = rx.recv().await {
            ch.observe(&sig);
            match sig {
                StreamSignal::Alive => {}
                StreamSignal::Skill(hit) => save(&db, Some(&ch), Owner { run_id: &rid, message_id: &mid, worker_id: None }, "read", &hit).await,
                StreamSignal::Session(id) => bind(&db, &turn, id).await,
                StreamSignal::Token(t) => ch.emit("token", json!({ "message_id": mid, "text": t }), &rid),
                StreamSignal::Thinking(t) => ch.emit("thinking", json!({ "message_id": mid, "text": t }), &rid),
                StreamSignal::Tool { tool_id, name, phase, summary } => ch.emit("tool", json!({ "tool_id": tool_id, "name": name, "phase": phase, "summary": summary }), &rid),
                StreamSignal::Question(question) => ch.emit("question", json!({ "message_id": mid, "cli": cli, "question": question }), &rid),
                StreamSignal::Usage { in_tok, out_tok, cost_micro_usd } => ch.emit("usage", json!({ "cli": cli, "input_tokens": in_tok, "output_tokens": out_tok, "cost_micro_usd": cost_micro_usd }), &rid),
            }
        }
    })
}
