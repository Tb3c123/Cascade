//! Mỗi chat một git worktree (bật theo từng chat): nhánh `cascade/<tên>-<mã>` tách từ nhánh đang
//! checkout của dự án, thư mục ở `CASCADE_DATA_DIR/worktrees/<dự án>/<thread>`. CLI chạy trong worktree;
//! tệp chỉ có trên máy (luật agent, `.ai/`, `node_modules`) được nối symlink từ thư mục chính.
pub mod api;
pub mod git;
pub mod merge;
pub mod ops;
pub mod pattern;
pub mod prepare;
pub mod routes;
pub mod share;
pub mod state;
pub mod store;
