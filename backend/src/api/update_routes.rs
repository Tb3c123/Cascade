//! Phiên bản CLI: chạy `cli_update.py` với tham số cố định và trả JSON của nó.

use crate::auth::middleware::AuthSession;
use crate::error::AppError;
use axum::extract::{Path, Query};
use axum::Json;
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Stdio;
use tokio::process::Command;

#[derive(Deserialize)]
pub struct StatusQuery {
    #[serde(default)]
    force: bool,
}

fn script() -> PathBuf {
    let mcp = std::env::var("CASCADE_MCP_SCRIPT").unwrap_or_else(|_| "backend/scripts/cascade_context_mcp.py".into());
    PathBuf::from(mcp).with_file_name("cli_update.py")
}

/// Chạy trong task riêng: đóng trang giữa chừng không làm dở việc cài.
async fn run(args: Vec<String>) -> Result<Json<Value>, AppError> {
    let task = tokio::spawn(async move {
        Command::new("python3").arg(script()).args(args).stdin(Stdio::null()).output().await
    });
    let out = task.await.map_err(|e| AppError::Internal(format!("cli update task: {e}")))?
        .map_err(|e| AppError::Internal(format!("cli update: {e}")))?;
    let body: Value = serde_json::from_slice(&out.stdout)
        .map_err(|_| AppError::Internal(format!("cli update: {}", String::from_utf8_lossy(&out.stderr).trim())))?;
    if out.status.success() {
        return Ok(Json(body));
    }
    Err(AppError::Conflict(body["error"].as_str().unwrap_or("Cập nhật thất bại.").to_string()))
}

fn known(cli: &str) -> Result<String, AppError> {
    matches!(cli, "agy" | "claude" | "codex").then(|| cli.to_string())
        .ok_or_else(|| AppError::BadRequest("CLI không hợp lệ.".into()))
}

pub async fn get_updates(AuthSession(_): AuthSession, Query(q): Query<StatusQuery>) -> Result<Json<Value>, AppError> {
    let mut args = vec!["status".to_string()];
    if q.force {
        args.push("--force".into());
    }
    run(args).await
}

pub async fn update_cli(AuthSession(_): AuthSession, Path(cli): Path<String>) -> Result<Json<Value>, AppError> {
    run(vec!["update".into(), known(&cli)?]).await
}

pub async fn rollback_cli(AuthSession(_): AuthSession, Path(cli): Path<String>) -> Result<Json<Value>, AppError> {
    run(vec!["rollback".into(), known(&cli)?]).await
}
