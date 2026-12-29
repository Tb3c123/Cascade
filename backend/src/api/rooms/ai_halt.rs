//! Dừng AI cả phòng: ai trong phòng cũng bấm dừng được, chỉ Host được bỏ dừng.
use super::peer::Peer;
use crate::auth::unix_now;
use crate::db::rooms::err;
use crate::error::AppError;
use crate::rooms::auto::ledger;
use crate::state::AppState;
use axum::extract::State;
use axum::Json;
use rusqlite::params;
use serde_json::{json, Value};

fn announce(st: &AppState, room_id: &str, at: Option<i64>, by: Option<&str>) -> Json<Value> {
    st.rooms.publish(room_id, json!({ "type": "ai_halted", "ai_halted_at": at, "ai_halted_by": by }));
    Json(json!({ "ai_halted_at": at, "ai_halted_by": by }))
}

pub async fn halt(State(st): State<AppState>, Peer(me): Peer) -> Result<Json<Value>, AppError> {
    let (now, room, by) = (unix_now(), me.room_id.clone(), me.display_name.clone());
    let running = st
        .db
        .run(move |c| {
            c.execute("UPDATE team_rooms SET ai_halted_at = ?2, ai_halted_by = ?3 WHERE id = ?1", params![room, now, by])
                .map_err(err)?;
            // Lượt của chính máy Host dừng ngay; máy Member thấy ở vòng kéo kế tiếp.
            ledger::stop_running(c, Some(("", &room)), now)
        })
        .await?;
    for (thread_id, run_id) in running {
        st.runs.stop(&thread_id, &run_id);
    }
    // Ping đến trong lúc dừng được đánh dấu bỏ qua, bỏ dừng không chạy dồn.
    crate::rooms::auto::run::kick(&st);
    Ok(announce(&st, &me.room_id, Some(now), Some(&me.display_name)))
}

pub async fn resume(State(st): State<AppState>, Peer(me): Peer) -> Result<Json<Value>, AppError> {
    me.host_only()?;
    let room = me.room_id.clone();
    st.db
        .run(move |c| {
            c.execute("UPDATE team_rooms SET ai_halted_at = NULL, ai_halted_by = NULL WHERE id = ?1", [room])
                .map_err(err)?;
            Ok(())
        })
        .await?;
    Ok(announce(&st, &me.room_id, None, None))
}
