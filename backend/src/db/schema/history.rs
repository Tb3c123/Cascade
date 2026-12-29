//! 0.44: chỉ mục toàn văn của tin nhắn và mục lục chặng. Chỉ thêm, để lùi về 0.43 vẫn chạy.
use crate::error::AppError;
use rusqlite::Connection;

/// `message_fts` không giữ bản sao nội dung (`content=''`): trích đoạn đọc lại từ `messages`.
/// Xóa tin → khóa ngoại xóa `message_docs` → trigger xóa dòng FTS5.
const DDL: &str = "
CREATE TABLE IF NOT EXISTS message_docs (
  doc_id INTEGER PRIMARY KEY,
  message_id TEXT NOT NULL UNIQUE REFERENCES messages(id) ON DELETE CASCADE,
  thread_id TEXT NOT NULL,
  seq INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS message_docs_thread ON message_docs(thread_id, seq);
CREATE VIRTUAL TABLE IF NOT EXISTS message_fts USING fts5(
  body, refs, content='', contentless_delete=1, tokenize='unicode61 remove_diacritics 2', prefix='2 3'
);
CREATE TRIGGER IF NOT EXISTS message_docs_ad AFTER DELETE ON message_docs BEGIN
  DELETE FROM message_fts WHERE rowid = old.doc_id;
END;
CREATE TABLE IF NOT EXISTS thread_segments (
  id INTEGER PRIMARY KEY,
  thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  start_seq INTEGER NOT NULL,
  end_seq INTEGER,
  started_at INTEGER NOT NULL,
  ended_at INTEGER,
  cli TEXT,
  native_id TEXT,
  reason TEXT,
  title TEXT,
  meta_json TEXT,
  UNIQUE (thread_id, start_seq)
);
";

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(DDL).map_err(|e| AppError::Internal(format!("init history ddl: {e}")))
}
