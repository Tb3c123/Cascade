//! Một dòng tin nhắn của thread.
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct MessageRow {
    pub id: String,
    pub thread_id: String,
    pub seq: i64,
    pub run_id: String,
    pub role: String,
    pub cli: Option<String>,
    pub content: String,
    pub status: String,
    pub created_at: i64,
}
