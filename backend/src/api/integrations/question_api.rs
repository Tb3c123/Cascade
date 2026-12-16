//! Internal endpoint for MCP `cascade_ask_question` across all 3 CLIs.

use crate::error::AppError;
use crate::runner::question;
use crate::state::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct QuestionReq {
    #[serde(default)]
    pub run_id: String,
    #[serde(default)]
    pub message_id: String,
    #[serde(default)]
    pub cli: String,
    pub question: Value,
}

pub async fn emit_question(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<QuestionReq>,
) -> Result<Json<Value>, AppError> {
    let tok = headers.get("x-internal-token").and_then(|v| v.to_str().ok()).unwrap_or("");
    if tok != st.internal_token {
        return Err(AppError::Unauthorized("Invalid internal token".into()));
    }
    let prompt = question::normalize("q-mcp", &req.question).ok_or_else(|| {
        AppError::BadRequest(format!("Câu hỏi sai định dạng, thẻ chưa hiển thị. Gửi lại theo dạng {}", question::SHAPE_HINT))
    })?;
    let ch = (!req.run_id.is_empty()).then(|| st.runs.get(&req.run_id)).flatten().ok_or_else(|| {
        AppError::NotFound("Không tìm thấy lượt chat, thẻ chưa hiển thị. Hãy hỏi bằng văn bản thường.".into())
    })?;
    let card = json!(prompt);
    ch.set_question(card.clone());
    ch.emit("question", json!({ "message_id": req.message_id, "cli": req.cli, "question": card }), &req.run_id);
    Ok(Json(json!({ "ok": true })))
}
