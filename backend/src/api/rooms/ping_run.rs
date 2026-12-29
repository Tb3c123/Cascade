//! Host bấm "Để máy này tự làm" trên một `@ping` nhắm chính máy Host.
use super::chat::set_status;
use super::input::{new_id, Input};
use super::peer::Peer;
use super::posts::{self, MessageReq};
use crate::db::rooms::{self, messages, Member, Message, Room};
use crate::error::AppError;
use crate::rooms::git_target::{directive, local_origin, GitTarget};
use crate::rooms::image_note;
use crate::rooms::peer_runtime::job::{self, Record, RunOpts, Started, Task};
use crate::rooms::peer_runtime::ping_store;
use crate::rooms::peer_runtime::watch::{self, Link};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};

async fn launch(st: &AppState, host: &str, room: Room, ping: &Message, mut opts: RunOpts) -> Result<Started, AppError> {
    opts.workspace_id = opts.workspace_id.filter(|w| !w.is_empty()).or_else(|| room.workspace_id.clone());
    let (cli, mode) = opts.check(st, "edit").await?;
    let git = GitTarget::of(&room);
    let origin = local_origin(st, opts.workspace_id.as_deref()).await;
    let prompt = format!(
        "[Ping phòng {}] {} nhắn cho máy này:\n\n{}{}{}\n\nLàm xong thì tóm tắt ngắn.",
        room.name, ping.sender_name, ping.body, image_note(ping.attachments.len()), directive(&git, &room.id, &format!("ping-{}", ping.seq), &origin)
    );
    let title = format!("[Ping] {}", ping.body.lines().next().unwrap_or(""));
    let record = Record {
        key: new_id("pa")?, content_hash: git.content_hash("ping", &room.id, &ping.id, "", &ping.body, ""),
        room_ref: room.id, agent_id: String::new(),
    };
    let remote = ping.member_id != host;
    let task = Task { title, workspace_id: opts.workspace_id, cli, mode, remote, ping: true, base: git.git_base_branch, ..Task::default() };
    job::start(st, task, record, prompt).await
}

/// Xong thì rep tin gốc, lỗi thì mở lại ping; cả hai đều báo vào kênh của tin gốc.
pub(super) async fn settle(st: AppState, me: Member, ping: Message, run: Started) {
    let done = watch::drive(st.clone(), Link { base: String::new(), token: String::new(), run }).await;
    let req = MessageReq {
        body: watch::headline("Ping", &done), branch: Some(done.branch.clone()), commit_sha: Some(done.commit_sha.clone()),
        channel_id: Some(ping.channel_id.clone()), reply_to_id: done.completed.then(|| ping.id.clone()),
        kind: Some("ai".into()),
        ..MessageReq::default()
    };
    let posted = posts::post(&st, me, req).await;
    if let Err(e) = &posted {
        tracing::warn!("Không báo được kết quả ping: {e}");
    }
    if posted.is_err() || !done.completed {
        if let Err(e) = set_status(&st, &ping.room_id, &ping.id, "acked").await {
            tracing::warn!("Không mở lại được ping: {e}");
        }
    }
}

pub async fn run(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((room_id, msg_id)): Path<(String, String)>,
    Input(opts): Input<RunOpts>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    me.host_only()?;
    let (rid, host) = (room_id.clone(), me.id.clone());
    let (room, ping) = st
        .db
        .run(move |c| {
            let ping = messages::get(c, &rid, &msg_id)?;
            if ping.target_member_id != host {
                return Err(AppError::BadRequest("Tin này không ping máy Host.".into()));
            }
            if !messages::take_ping(c, &rid, &msg_id)? {
                return Err(ping_store::busy(&ping.ping_status));
            }
            Ok((rooms::get_room(c, &rid)?, ping))
        })
        .await?;
    match launch(&st, &me.id, room, &ping, opts).await {
        Ok(run) => {
            set_status(&st, &room_id, &ping.id, "working").await?;
            let out = json!({ "thread_id": run.thread_id, "run_id": run.run_id, "branch": run.branch });
            tokio::spawn(settle(st, me, ping, run));
            Ok((StatusCode::CREATED, Json(out)))
        }
        Err(e) => {
            set_status(&st, &room_id, &ping.id, "acked").await?;
            Err(e)
        }
    }
}
