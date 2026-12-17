use super::stream::{RunHub, StopStatus};

impl RunHub {
    /// Dừng run rồi chờ nó lưu xong trạng thái; trả `false` nếu quá hạn mà run chưa kết thúc.
    pub async fn stop_and_wait(&self, thread_id: &str, run_id: &str, timeout: std::time::Duration) -> bool {
        if self.stop(thread_id, run_id) != StopStatus::Stopping { return true; }
        let Some(ch) = self.get(run_id) else { return true };
        let deadline = tokio::time::Instant::now() + timeout;
        while !ch.is_finished() {
            if tokio::time::Instant::now() >= deadline { return false; }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        true
    }
}
