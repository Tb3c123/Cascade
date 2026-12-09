# Đặc tả MVP OmniChat

## Tầm nhìn và mục tiêu

OmniChat là Unified Web Chat cho ba CLI chính chủ `agy`, `claude` và `codex`.
Người dùng có thể đổi CLI trong cùng một Thread và tiếp tục công việc từ một giao diện Web.

## Chế độ làm việc

- **Chat tự do** chạy trong sandbox riêng của Thread, tách khỏi cây Workspace.
- **Chat gắn Project** chạy tại một thư mục con đã xác thực trong `/mnt/disk1/Workspace/*`.
- Thread gắn Project mặc định dùng mức thực thi **`Auto`**; hỗ trợ **4 nấc thống nhất (`Plan` / `Edit` / `Auto` / `Turbo`)** đồng bộ qua 3 CLI (`agy`, `claude`, `codex`) ngay trên thanh chat, kèm tooltip hiển thị đúng cờ CLI đang áp dụng.
- Chế độ thực thi được chốt khi bắt đầu lượt và giữ nguyên qua các lần failover của lượt đó; enum **`Request`** (hỏi duyệt từng lệnh 2 chiều) được chừa sẵn trong lược đồ cho bản mở rộng sau MVP.

## Unified Thread

- Mỗi Thread giữ tối đa một native session cho mỗi CLI. SQLite lưu ánh xạ theo cặp `(thread_id, cli)`.
- Khi quay về CLI đã có session, tiếp tục bằng cờ resume tương ứng (`--resume`, `-r` hoặc `codex exec resume`).
- Khi đổi CLI giữa chừng, đính kèm bản tóm tắt và các lượt gần nhất trong ngân sách ngữ cảnh. Nếu CLI đích đã có session, chỉ chuyển phần hội thoại còn thiếu.
- Đặt tên native session Claude bằng `-n "[OmniChat] <Tiêu đề>"`.
- Tóm tắt khi chuyển mạch, đặt tiêu đề và healthcheck đều chạy ephemeral. Claude dùng `--no-session-persistence`, Codex dùng `codex exec --ephemeral`.
- Với agy, tác vụ nền chỉ dùng lệnh không tạo native session hoặc chuyển sang adapter hỗ trợ ephemeral.
- Khi xóa Thread, mặc định giữ native session. Tùy chọn dọn chỉ áp dụng cho ID do OmniChat tạo và ghi nhận quyền sở hữu. Session mở tay được giữ nguyên.
- Nếu resume thất bại vì thiếu native session, báo lỗi và yêu cầu người dùng xác nhận đặt lại ánh xạ trước khi tạo session thay thế.

## Failover và quota

- Khi gặp HTTP 429, đi tiếp theo thứ tự `agy → claude → codex`, bắt đầu từ CLI đang dùng và bỏ qua CLI còn cooldown.
- Tự failover trước khi có đầu ra hiển thị hoặc tác vụ có khả năng gây tác dụng phụ. Nếu đã có tiến độ, lưu phần kết quả và để người dùng quyết định gửi lại.
- Hiển thị quota ba CLI, nguồn dữ liệu, thời điểm cập nhật và thời hạn cooldown. Dùng `Retry-After` nếu CLI cung cấp.
- Lấy số liệu agy từ `agy usage --json`. Tổng hợp usage và cost của Claude/Codex từ JSON stream và log cục bộ khi có dữ liệu.
- Hiển thị dữ liệu thiếu là chưa biết. Usage ghi nhận tại máy và hạn mức do nhà cung cấp báo được hiển thị riêng.

## Trải nghiệm chat

- SSE truyền token, hoạt động công cụ, chuyển CLI, failover, usage và trạng thái kết thúc.
- Stop hủy lượt đang chạy ngay, giữ phần trả lời đã nhận và chấm dứt nhóm tiến trình CLI.
- Render Markdown an toàn, có nút Copy cho khối code và khung Tool/Activity Log thu gọn.
- Cho phép đính kèm ảnh và file nhỏ. Giới hạn MVP là 10 MiB mỗi tệp, tối đa 5 tệp mỗi lượt.
- Tìm theo tên dự án, tiêu đề và nội dung Thread; đổi tên và xóa Thread.
- Thanh bên trái bố trí dạng cây Dự án / Hội thoại kiểu Antigravity: nút `+ Cuộc trò chuyện mới` tạo hội thoại tự do (`ws = null`) tách riêng ở mục **Tự do**; mục **Dự án** gom theo từng thư mục Workspace với nút `+` tạo nhanh hội thoại trong dự án và đóng/mở từng thư mục.

## Bảo mật tự lưu trữ

- Xác thực ứng dụng hoạt động offline và không tốn phí. Các CLI vẫn cần kết nối tới nhà cung cấp để trả lời.
- Dùng mật khẩu mạnh, lưu hash Argon2id và yêu cầu TOTP 6 số theo RFC 6238, tương thích Google Authenticator và iOS Passwords.
- Khóa luồng đăng nhập 15 phút sau 5 lần sai mật khẩu hoặc TOTP. Ghi bộ đếm trong SQLite.
- Dùng session token ngẫu nhiên trong cookie HttpOnly, SameSite=Lax và Secure khi qua HTTPS. SQLite lưu hash token và thời hạn.
- «Đăng xuất mọi thiết bị» thu hồi toàn bộ session. Kiểm tra Origin và token CSRF trên các yêu cầu thay đổi trạng thái.
- Để thêm lớp Email OTP ở Cloudflare Tunnel, tạo ứng dụng Self-hosted trong Zero Trust Access, gắn hostname của Tunnel, bật One-time PIN và giới hạn policy theo email cho phép.

## Ngoài phạm vi MVP

- Nhiều người dùng, phân quyền nhóm, đồng bộ đa máy và nhập native session mở tay.
- Nhà cung cấp ngoài ba CLI, tác vụ nền tự trị và xử lý tệp vượt giới hạn đính kèm.

## Lộ trình

1. Nền tảng và xác thực, SQLite, workspace allowlist và cấu hình container CasaOS.
2. Chat với một CLI, Thread, SSE, Stop, Markdown và đính kèm.
3. Ba adapter CLI, resume, handoff, quota và failover theo cooldown.
4. Hoàn thiện tìm kiếm và quản lý Thread, kiểm thử quyền truy cập, xác thực và vận hành CasaOS.
