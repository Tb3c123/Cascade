//! Bảng `shared_reports`: lưu link chia sẻ báo cáo HTML tự hủy sau 48h.
use crate::error::AppError;
use rusqlite::Connection;

pub fn init(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS shared_reports (
          id TEXT PRIMARY KEY,
          token_hash TEXT NOT NULL UNIQUE,
          title TEXT NOT NULL,
          source_path TEXT NOT NULL,
          expires_at INTEGER NOT NULL,
          revoked INTEGER NOT NULL DEFAULT 0 CHECK (revoked IN (0,1)),
          created_at INTEGER NOT NULL,
          token_enc TEXT
        );
        CREATE INDEX IF NOT EXISTS shared_reports_expires ON shared_reports(expires_at);",
    )
    .map_err(|e| AppError::Internal(format!("init shared_reports: {e}")))?;
    // Nâng cấp từ 0.21.2: bảng cũ chưa có cột lưu token mã hóa.
    super::columns::ensure_column(conn, "shared_reports", "token_enc", "TEXT")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_upgrades_0_21_2_table_and_is_idempotent() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE shared_reports (id TEXT PRIMARY KEY, token_hash TEXT NOT NULL UNIQUE,
             title TEXT NOT NULL, source_path TEXT NOT NULL, expires_at INTEGER NOT NULL,
             revoked INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL);
             INSERT INTO shared_reports VALUES ('sh_old', 'h', 't', 'p', 1, 0, 1);",
        )
        .unwrap();
        init(&conn).unwrap();
        init(&conn).unwrap();
        let enc: Option<String> = conn
            .query_row("SELECT token_enc FROM shared_reports WHERE id = 'sh_old'", [], |r| r.get(0))
            .unwrap();
        assert!(enc.is_none());
    }
}
