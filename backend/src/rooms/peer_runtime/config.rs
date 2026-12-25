//! Cấu hình chạy của Agent mình trên máy Member (Host không lưu và không thấy).
use crate::api::rooms::input::Input;
use crate::api::rooms::work::agent_input::{apply, AgentReq};
use crate::auth::middleware::AuthSession;
use crate::db::rooms::joined;
use crate::db::rooms::work::agents::{self, Agent, Local};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::Json;

/// Cấu hình đang lưu cho đúng phòng này; chưa có thì trả mặc định.
async fn load(st: &AppState, joined_id: String, agent_id: String) -> Result<Local, AppError> {
    st.db
        .run(move |c| {
            if !joined::list_all(c)?.iter().any(|j| j.id == joined_id) {
                return Err(AppError::NotFound("Máy này không còn ở trong phòng đó.".into()));
            }
            Ok(agents::local_in(c, &joined_id, &agent_id)?.unwrap_or_default())
        })
        .await
}

pub async fn get(State(st): State<AppState>, AuthSession(_): AuthSession, Path((joined_id, agent_id)): Path<(String, String)>) -> Result<Json<Local>, AppError> {
    Ok(Json(load(&st, joined_id, agent_id).await?))
}

pub async fn put(
    State(st): State<AppState>,
    AuthSession(_): AuthSession,
    Path((joined_id, agent_id)): Path<(String, String)>,
    Input(req): Input<AgentReq>,
) -> Result<Json<Local>, AppError> {
    let mut local = load(&st, joined_id.clone(), agent_id.clone()).await?;
    // Chỉ để kiểm tra dữ liệu; tên và vai trò của Agent do Host giữ.
    let mut agent = Agent {
        id: agent_id.clone(), room_id: joined_id.clone(), owner_member_id: String::new(), name: String::new(),
        role: String::new(), cli_label: local.cli.clone(), enabled: true, created_at: 0,
    };
    apply(&st.config, &mut agent, &mut local, req)?;
    let row = local.clone();
    st.db.run(move |c| agents::save_local(c, &agent_id, &joined_id, &row)).await?;
    Ok(Json(local))
}
