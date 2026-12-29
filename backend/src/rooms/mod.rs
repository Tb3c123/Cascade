//! Teams Room: trạng thái trực tuyến trong bộ nhớ.
pub mod auto;
pub mod clone;
pub mod git_target;
pub mod hub;
pub mod issue_thread;
pub mod peer_runtime;
pub use hub::RoomHub;

/// Dòng nhắc trong prompt ping: CLI chỉ nhận chữ, không nhận ảnh đính kèm.
pub fn image_note(count: usize) -> String {
    if count == 0 {
        return String::new();
    }
    format!("\n\nLưu ý: Tin có {count} ảnh đính kèm mà bạn không xem được.")
}
