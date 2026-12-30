//! SQLite connection pool wrapper running blocking queries off Tokio threads.

pub mod auth;
pub use auth::{attempt_repo, auth_repo, linked_repo, passkey_repo, recovery_repo};
pub mod cli_session_repo;
pub mod crew_repo;
pub mod ledger_repo;
pub mod lifecycle_repo;
pub mod rooms;
pub mod run_repo;
pub mod schema;
pub mod settings_repo;
pub mod skill_repo;
pub mod thread_repo;
pub mod usage_repo;
pub mod worker_cleanup;
pub mod worker_repo;

use crate::error::AppError;
use rusqlite::Connection;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| AppError::Internal(format!("create db dir: {e}")))?;
        }
        let conn = Connection::open(path)
            .map_err(|e| AppError::Internal(format!("open sqlite: {e}")))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;
             PRAGMA synchronous = NORMAL;
             PRAGMA journal_size_limit = 8388608;",
        )
        .map_err(|e| AppError::Internal(format!("sqlite pragmas: {e}")))?;
        schema::init_schema(&conn)?;
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub async fn run<F, T>(&self, f: F) -> Result<T, AppError>
    where
        F: FnOnce(&Connection) -> Result<T, AppError> + Send + 'static,
        T: Send + 'static,
    {
        let conn = Arc::clone(&self.conn);
        tokio::task::spawn_blocking(move || {
            let guard = conn
                .lock()
                .map_err(|_| AppError::Internal("db mutex poisoned".to_string()))?;
            f(&guard)
        })
        .await
        .map_err(|e| AppError::Internal(format!("db task join: {e}")))?
    }

    pub fn ping_sync(&self) -> Result<(), AppError> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| AppError::Internal("db mutex poisoned".to_string()))?;
        guard
            .query_row("SELECT 1", [], |row| row.get::<_, i64>(0))
            .map_err(|e| AppError::Internal(format!("db ping: {e}")))?;
        Ok(())
    }

    pub fn checkpoint_sync(&self) -> Result<(), AppError> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| AppError::Internal("db mutex poisoned".to_string()))?;
        guard
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(|e| AppError::Internal(format!("db checkpoint: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wal_limit_and_checkpoint_enabled() {
        let p = std::env::temp_dir().join(format!("cascade_wal_test_{}.db", std::process::id()));
        let _ = fs::remove_file(&p);
        let db = Db::open(&p).unwrap();
        let limit: i64 = db.conn.lock().unwrap().query_row("PRAGMA journal_size_limit;", [], |r| r.get(0)).unwrap();
        assert_eq!(limit, 8_388_608);
        db.checkpoint_sync().unwrap();
        let _ = fs::remove_file(&p);
        let _ = fs::remove_file(format!("{}-wal", p.display()));
        let _ = fs::remove_file(format!("{}-shm", p.display()));
    }
}
