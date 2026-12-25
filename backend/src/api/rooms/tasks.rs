//! Tạo và cập nhật việc chung của phòng.
use super::input::{link, new_id, optional, required, Input};
use super::peer::Peer;
use crate::auth::unix_now;
use crate::db::rooms::{tasks, Task};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct TaskReq {
    title: Option<String>,
    assignee: Option<String>,
    status: Option<String>,
    branch: Option<String>,
    report_url: Option<String>,
}

/// Áp các trường được gửi lên vào việc, giữ nguyên trường vắng mặt.
fn apply(task: &mut Task, req: TaskReq) -> Result<(), AppError> {
    if let Some(v) = req.title {
        task.title = required(&v, "Tiêu đề việc", 300)?;
    }
    if let Some(v) = req.assignee {
        task.assignee = optional(&v, "Người nhận việc", 60)?;
    }
    if let Some(v) = req.status {
        if !["todo", "doing", "done"].contains(&v.as_str()) {
            return Err(AppError::BadRequest("Trạng thái phải là todo, doing hoặc done.".into()));
        }
        task.status = v;
    }
    if let Some(v) = req.branch {
        task.branch = optional(&v, "Tên nhánh", 200)?;
    }
    if let Some(v) = req.report_url {
        task.report_url = link(&v)?;
    }
    Ok(())
}

fn publish(st: &AppState, task: &Task) {
    st.rooms.publish(&task.room_id, json!({ "type": "task_upserted", "task": task }));
}

pub async fn create(
    State(st): State<AppState>,
    Peer(me): Peer,
    Input(mut req): Input<TaskReq>,
) -> Result<(StatusCode, Json<Task>), AppError> {
    let now = unix_now();
    req.title = Some(req.title.unwrap_or_default());
    req.status = None;
    let mut task = Task {
        id: new_id("tk")?, room_id: me.room_id, title: String::new(), assignee: String::new(),
        status: "todo".into(), branch: String::new(), report_url: String::new(),
        created_at: now, updated_at: now,
    };
    apply(&mut task, req)?;
    let row = task.clone();
    st.db.run(move |c| tasks::upsert(c, &row)).await?;
    publish(&st, &task);
    Ok((StatusCode::CREATED, Json(task)))
}

pub async fn update(
    State(st): State<AppState>,
    Peer(me): Peer,
    Path((_, task_id)): Path<(String, String)>,
    Input(req): Input<TaskReq>,
) -> Result<Json<Task>, AppError> {
    let task = st
        .db
        .run(move |c| {
            let mut task = tasks::get(c, &me.room_id, &task_id)?;
            apply(&mut task, req)?;
            task.updated_at = unix_now();
            tasks::upsert(c, &task)?;
            Ok(task)
        })
        .await?;
    publish(&st, &task);
    Ok(Json(task))
}
