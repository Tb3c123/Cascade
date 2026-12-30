//! Chuyển tiếp luồng của worker chạy trong Thread vai trò: vừa phát ở Thread đích, vừa ở phiên gọi.
use super::{crew_bridge::LiveSeat, delegate::DelegateReq, delegate_forward::Batch};
use crate::db::Db;
use crate::runner::{process::StreamSignal, stream::RunChannel};
use crate::session::forward;
use crate::skills::record::{save, Owner};
use serde_json::json;
use std::sync::Arc;
use tokio::sync::mpsc;

#[allow(clippy::too_many_arguments)]
pub fn spawn(
    mut rx: mpsc::UnboundedReceiver<StreamSignal>, tch: Arc<RunChannel>, cch: Option<Arc<RunChannel>>,
    req: &DelegateReq, wid: &str, (db, turn): (Db, forward::Turn), trid: &str, amid: &str, mut live: LiveSeat,
) -> tokio::task::JoinHandle<(String, String)> {
    let (trid, amid) = (trid.to_string(), amid.to_string());
    let mut batch = Batch::new(cch, db.clone(), req, wid, &turn.cli);
    tokio::spawn(async move {
        let (mut think, mut text) = (String::new(), String::new());
        while let Some(sig) = batch.recv(&mut rx).await {
            tch.observe(&sig);
            let (is_think, delta) = match sig {
                StreamSignal::Skill(hit) => {
                    save(&db, Some(&tch), Owner { run_id: &trid, message_id: &amid, worker_id: None }, "read", &hit).await;
                    continue;
                }
                StreamSignal::Session(id) => { forward::bind(&db, &turn, id).await; continue; }
                StreamSignal::Token(t) => { tch.emit("token", json!({"message_id": amid, "text": t}), &trid); (false, t) }
                StreamSignal::Thinking(t) => { tch.emit("thinking", json!({"message_id": amid, "text": t}), &trid); (true, t) }
                StreamSignal::Tool { tool_id, name, phase, summary } => {
                    let msg = format!("\n[tool: {name}] {summary}\n");
                    tch.emit("tool", json!({"tool_id": tool_id, "name": name, "phase": phase, "summary": summary}), &trid);
                    if name.is_empty() { continue; }
                    (true, msg)
                }
                _ => continue,
            };
            if is_think { think.push_str(&delta) } else { text.push_str(&delta) }
            if is_think { live.tick(&think).await; }
            batch.push(is_think, &delta);
        }
        batch.flush();
        (think, text)
    })
}
