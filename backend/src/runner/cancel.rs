//! Hủy phân tầng: Dừng một run thì dừng luôn mọi run con đã gắn vào nó.
use super::stream::RunChannel;
use std::sync::{Arc, Weak};
use tokio::sync::watch;

impl RunChannel {
    pub fn cancel_rx(&self) -> watch::Receiver<bool> {
        self.cancel_tx.subscribe()
    }

    pub fn is_cancelled(&self) -> bool {
        *self.cancel_tx.borrow()
    }

    /// Gắn run con; cha đã bị Dừng thì con bị Dừng ngay.
    pub fn attach_child(&self, child: &Arc<RunChannel>) {
        {
            let mut g = self.children.lock().unwrap_or_else(|e| e.into_inner());
            g.retain(|c| c.strong_count() > 0);
            g.push(Arc::downgrade(child));
        }
        // Kiểm tra sau khi đẩy vào danh sách để không lọt lệnh Dừng đến xen giữa.
        if self.is_cancelled() {
            child.cancel();
        }
    }

    pub fn cancel(&self) {
        // `send` bỏ qua giá trị khi chưa có receiver (CLI chưa kịp chạy), nên dùng `send_replace`.
        self.cancel_tx.send_replace(true);
        let live: Vec<_> = self.children.lock().unwrap_or_else(|e| e.into_inner()).iter().filter_map(Weak::upgrade).collect();
        for child in live {
            child.cancel();
        }
    }
}
