//! Vòng đời phiên CLI gốc của một thread: tên hội thoại, khối ngữ cảnh, lưu mã và kiểm tra còn tồn tại.

pub mod bridge;
pub mod compact;
pub mod context_size;
pub mod current;
pub mod forward;
pub mod gate;
pub mod header;
pub mod legacy;
pub mod locks;
pub mod rotate;
pub mod store;
pub mod report;
pub mod title;
pub mod visible;
