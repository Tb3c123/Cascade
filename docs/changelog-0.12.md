# Changelog — Cascade 0.12

## [0.12.5] — 21/12/2026
- Tối ưu tốc độ build Desktop trên GitHub Actions: chỉ build macOS Apple Silicon (`aarch64-apple-darwin`) và Windows NSIS (`.exe`), bỏ `staticlib`/`cdylib`, dùng `lto = "thin"` + `codegen-units = 16`, sửa lỗi thiếu lockfile `desktop/package-lock.json` và bổ sung hướng dẫn cài đặt 3 bước trong Release.

## [0.12.4] — 21/12/2026
- Gỡ nút **Liên kết thư mục** bị trùng trên hàng `DỰ ÁN` ở Sidebar (chỉ giữ nút `+` mở hộp thoại 2 tab *Tạo dự án* / *Liên kết thư mục*).
- Thêm **+ Tạo thư mục** trực tiếp trong hộp thoại chọn thư mục (`POST /api/fs/dirs`).
- Khi đổi/gắn thư mục cho project có sẵn (`PATCH /api/workspaces/:id`), tự động đồng bộ project JSON của `agy` (`agy_project::resolve_or_create`) và cập nhật `workspace_path` cho các hội thoại hiện có để cả 3 CLI (`agy`, `claude`, `codex`) chạy đúng thư mục mới.

## [0.12.3] — 21/12/2026
- Làm rõ UI **gắn, chọn & đổi thư mục Project** trên cả Web/NAS và Desktop: thêm nút **Liên kết thư mục** ngay cạnh `+` trên hàng `DỰ ÁN`, mục **Gắn / Đổi thư mục…** trong menu `⋮` của từng project có sẵn (`PATCH /api/workspaces/:id`), và hộp thoại duyệt thư mục trực tiếp trên Web/NAS (`GET /api/fs/dirs`).

## [0.12.2] — 21/12/2026
- Hỗ trợ **tạo & liên kết thư mục Project** (`linked_workspaces` trong SQLite): có thể liên kết bất kỳ thư mục mã nguồn có sẵn nào trên máy (`mode: "link"`) hoặc tạo project tại thư mục cha tùy chọn mà không xả file vào repo gốc; gỡ liên kết không bao giờ xóa thư mục gốc trên đĩa.
- Chuẩn bị **ứng dụng Desktop native cho Windows & macOS** (`desktop/`, Tauri v2, Local-first): sửa 6 điểm tương thích Windows/macOS trong `backend/` (`taskkill` dừng cây tiến trình, `#[cfg(unix)]` cho PTY, `symlink_dir`/`symlink_file`, `std::env::temp_dir()`, bind `127.0.0.1:0`, tự đăng nhập khi chạy `CASCADE_LOCAL_DESKTOP=1`) và thêm workflow `.github/workflows/desktop-release.yml` tự động build `.msi`/`.exe` và `.dmg`/`.app`.

## [0.12.1] — 21/12/2026
- Nâng cấp `delegate_to_cli` thêm công cụ `wait_delegate`: khi worker chạy quá 140s, MCP trả ngay `DELEGATE_RUNNING job_id=...` trước trần timeout 3 phút của `agy` để Lead gọi `wait_delegate` chờ tiếp im lặng trong cùng một lượt (loại bỏ hoàn toàn vòng lặp `schedule` 90 giây).
- Nhắc bắt buộc in dòng badge `🎭 Role: <role> (<project>) | 🧩 Skills: <skills | none>` ở đầu câu trả lời cuối ngay trong `[Cascade Context]` (`header.rs`) và `AGENTS.local.md`.

## [0.12.0] — 21/12/2026
- Hỗ trợ **MCP tùy chỉnh** (`Giai đoạn C`): thêm, sửa, xóa, bật/tắt, chọn CLI (`agy`, `claude`, `codex`), kiểm tra kết nối (`initialize` + `tools/list`) cho các MCP HTTP hoặc `stdio` ngoài danh mục gợi ý (ví dụ KOA Gateway). Khóa/biến môi trường được mã hóa bằng khóa chủ và không trả lại qua API.
- Tự động quét và hiển thị **MCP cài ngoài (External)** từ `~/.claude.json`, `$CODEX_HOME/config.toml` và `agy mcp list` kèm nút *Quét lại* trong tab **Cài đặt › MCP**.
