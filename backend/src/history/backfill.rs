//! Lập chỉ mục cho tin cũ sau khi khởi động: tin mới trước, từng lô nhỏ để không giữ khóa DB lâu.
use super::{atomic, db_err, index};
use crate::db::Db;
use crate::error::AppError;
use rusqlite::Connection;
use std::time::Duration;

const MAX_BYTES: usize = 1 << 20;
const PAUSE: Duration = Duration::from_millis(50);

pub fn spawn(db: Db) {
    tokio::spawn(async move {
        match run(&db).await {
            Ok(0) => {}
            Ok(n) => tracing::info!("Đã lập chỉ mục lịch sử cho {n} tin cũ"),
            Err(e) => tracing::warn!("Lập chỉ mục lịch sử dừng giữa chừng, lần khởi động sau làm tiếp: {e}"),
        }
    });
}

pub async fn run(db: &Db) -> Result<usize, AppError> {
    let (mut total, mut before) = (0, i64::MAX);
    loop {
        let (done, next) = db.run(move |conn| batch(conn, before)).await?;
        total += done;
        let Some(next) = next else { return Ok(total) };
        before = next;
        tokio::time::sleep(PAUSE).await;
    }
}

/// Một lô tối đa 100 tin hoặc khoảng 1 MB. Trả `(số tin, mốc rowid cho lô sau)`; mốc luôn lùi
/// nên một tin lỗi không làm vòng lặp kẹt lại.
pub fn batch(conn: &Connection, before: i64) -> Result<(usize, Option<i64>), AppError> {
    let mut stmt = conn.prepare(
        "SELECT m.rowid, m.id FROM messages m WHERE m.rowid < ?1 AND m.status NOT IN ('pending','streaming')
           AND NOT EXISTS (SELECT 1 FROM message_docs d WHERE d.message_id = m.id)
         ORDER BY m.rowid DESC LIMIT 100",
    ).map_err(db_err)?;
    let rows = stmt.query_map([before], |r| Ok((r.get(0)?, r.get(1)?))).map_err(db_err)?
        .collect::<Result<Vec<(i64, String)>, _>>().map_err(db_err)?;
    atomic(conn, || {
        let (mut done, mut bytes, mut last) = (0, 0, None);
        for (rowid, id) in rows {
            match index::index_message(conn, &id) {
                Ok(n) => { done += 1; bytes += n; }
                Err(e) => tracing::warn!("Bỏ qua tin {id} khi lập chỉ mục: {e}"),
            }
            last = Some(rowid);
            if bytes >= MAX_BYTES { break; }
        }
        Ok((done, last))
    })
}
