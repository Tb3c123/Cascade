//! Kênh phát sự kiện và presence của từng phòng; một thành viên mở nhiều tab được đếm riêng.
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::broadcast;

struct RoomLive {
    tx: broadcast::Sender<Value>,
    /// member_id → số kết nối đang mở.
    online: BTreeMap<String, usize>,
}

impl RoomLive {
    fn new() -> Self {
        Self { tx: broadcast::channel(256).0, online: BTreeMap::new() }
    }

    fn announce(&self) {
        let ids: Vec<&String> = self.online.keys().collect();
        let _ = self.tx.send(json!({ "type": "presence", "online_member_ids": ids }));
    }
}

#[derive(Default)]
pub struct RoomHub {
    rooms: Mutex<HashMap<String, RoomLive>>,
}

/// Giữ một kết nối trực tuyến; bị drop thì tự rời phòng.
pub struct Presence {
    hub: Arc<RoomHub>,
    room_id: String,
    member_id: String,
}

impl RoomHub {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, RoomLive>> {
        self.rooms.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn join(self: &Arc<Self>, room_id: &str, member_id: &str) -> (broadcast::Receiver<Value>, Presence) {
        let mut rooms = self.lock();
        let live = rooms.entry(room_id.to_string()).or_insert_with(RoomLive::new);
        let rx = live.tx.subscribe();
        *live.online.entry(member_id.to_string()).or_insert(0) += 1;
        live.announce();
        let guard = Presence { hub: self.clone(), room_id: room_id.into(), member_id: member_id.into() };
        (rx, guard)
    }

    pub fn publish(&self, room_id: &str, event: Value) {
        if let Some(live) = self.lock().get(room_id) {
            let _ = live.tx.send(event);
        }
    }

    pub fn online(&self, room_id: &str) -> Vec<String> {
        self.lock().get(room_id).map(|l| l.online.keys().cloned().collect()).unwrap_or_default()
    }

    /// Phòng bị xóa: bỏ sender để mọi WebSocket đang nghe tự đóng.
    pub fn close(&self, room_id: &str) {
        self.lock().remove(room_id);
    }
}

impl Drop for Presence {
    fn drop(&mut self) {
        let mut rooms = self.hub.lock();
        let Some(live) = rooms.get_mut(&self.room_id) else { return };
        if let Some(count) = live.online.get_mut(&self.member_id) {
            *count -= 1;
            if *count == 0 {
                live.online.remove(&self.member_id);
                live.announce();
            }
        }
        if live.online.is_empty() {
            rooms.remove(&self.room_id);
        }
    }
}
