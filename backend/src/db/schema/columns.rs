//! Thêm cột còn thiếu cho bảng cũ khi nâng cấp phiên bản.
use crate::error::AppError;
use rusqlite::Connection;

pub(super) fn ensure_column(conn: &Connection, table: &str, column: &str, ty: &str) -> Result<(), AppError> {
    let migrate = || -> rusqlite::Result<()> {
        let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let columns = stmt.query_map([], |r| r.get::<_, String>(1))?;
        for name in columns {
            if name? == column { return Ok(()); }
        }
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {ty}"))
    };
    migrate().map_err(|e| AppError::Internal(format!("migrate {table}.{column}: {e}")))
}
