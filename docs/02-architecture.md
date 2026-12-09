# Kiến trúc OmniChat

## Một container CasaOS

- Backend viết bằng Rust, dùng Axum cho HTTP/SSE, Tokio cho I/O và tiến trình, rusqlite cho SQLite.
- SQLite chạy WAL tại `/DATA/AppData/omnichat/omnichat.db`. Mở foreign keys trên từng kết nối và cấu hình thời gian chờ khi DB bận.
- Chạy truy vấn rusqlite trên luồng blocking. Dùng `CARGO_TARGET_DIR=/tmp/cargo-target` khi build Rust.
- React/Vite, TypeScript và Tailwind CSS build thành tài nguyên tĩnh. Axum phục vụ frontend và API cùng origin trên cổng 8098.
- `docker-compose.yml` định nghĩa bước build. `casaos-compose.yml` dùng image đã build và không có `build:`.
- Image chứa sẵn ba binary chính chủ `agy`, `claude`, `codex`. Cố định phiên bản và kiểm tra cờ CLI trên image trước khi phát hành.
- Mount `/DATA/AppData/{antigravity-cli,claude-cli,codex-cli,omnichat}` và `/mnt/disk1/Workspace` tại cùng đường dẫn trong container.
- Cấu hình từng CLI dùng thư mục trạng thái được mount của chính nó. Container không mount `docker.sock` và ứng dụng không đọc hay trích xuất OAuth token.

## Đường đi của một lượt chat

1. API xác thực phiên, chuẩn hóa cwd, kiểm tra tệp đính kèm và ghi lượt vào SQLite.
2. Runner giữ một lượt hoạt động trên mỗi Thread và cố định mode, cwd, model cho lượt đó.
3. Runner lấy native session nếu có, chuyển ngữ cảnh thiếu khi đổi CLI và khởi chạy bằng argv. Prompt và đường dẫn được truyền dưới dạng dữ liệu.
4. Adapter chuẩn hóa JSON stream thành sự kiện SSE, ghi native session ID và tích lũy usage.
5. Stop hủy độc lập với kết nối SSE, kết thúc nhóm tiến trình và lưu trạng thái `cancelled`. Mất kết nối SSE vẫn cho phép mở lại luồng.
6. Sau HTTP 429, Runner cập nhật cooldown và thử CLI kế tiếp nếu chưa có đầu ra hiển thị hay tác dụng phụ. Cả lượt dùng chung mã định danh để đối soát.

## Adapter CLI không tương tác

| CLI | Lượt mới | Tiếp tục và tác vụ nền |
| --- | --- | --- |
| agy | `agy -p --output-format stream-json` cùng model và effort `low` hoặc `medium` | Thêm `-r <cid>` khi resume. Tác vụ nền chỉ dùng lệnh không tạo session hoặc chuyển adapter. |
| claude | `claude -p --output-format stream-json -n "[OmniChat] <Title>"` | Thêm `-r <session_id>` khi resume. Tác vụ nền dùng `--no-session-persistence`. |
| codex | `codex exec --json --skip-git-repo-check` | Dùng `codex exec resume <thread_id>` với các tùy chọn phù hợp lệnh resume. Tác vụ nền dùng `codex exec --ephemeral`. |

| Mức thực thi | `agy` | `claude` | `codex` |
| --- | --- | --- | --- |
| `plan` (Chỉ đọc) | `--mode plan` | `--permission-mode plan --disallowedTools Edit,Write,Bash` | `--sandbox read-only -c 'approval_policy="never"'` |
| `edit` (Sửa tệp) | `--mode accept-edits` | `--permission-mode acceptEdits --permission-prompts none` | `--sandbox workspace-write --approve-for-me` |
| `auto` *(Mặc định)* | `--mode auto` | `--permission-mode auto` | `--sandbox workspace-write -c 'approval_policy="never"'` |
| `turbo` (Toàn quyền) | `--dangerously-skip-permissions` | `--permission-mode bypassPermissions --dangerously-skip-permissions` | `--dangerously-bypass-approvals-and-sandbox` |

Runner dùng chế độ không tương tác, đóng stdin sau khi truyền prompt và chuẩn hóa `cwd` theo allowlist `/mnt/disk1/Workspace/*` trong Rust.
Trong container CasaOS chuẩn không có user namespace (`bwrap` không khả dụng), `plan` chặn ghi qua cờ CLI và `codex` ghi file có thể chọn `turbo` trong `cwd` đã khóa allowlist; chừa sẵn luồng 2 chiều `request` (`agy acp` / `--permission-prompts host` / `codex app-server`) cho bản sau MVP.
Mỗi lượt chỉ thấy vùng làm việc đã chọn, tệp đính kèm được cấp và trạng thái của CLI đang chạy.
Vùng trạng thái CLI ghi riêng với Project và thư mục dữ liệu ứng dụng. Chat tự do có thư mục riêng theo Thread.

## Quota Collector

- Cache 30 giây theo CLI. Refresh đồng thời dùng chung một lượt thu thập.
- Chạy `agy usage --json` với timeout. Lưu snapshot thành công gần nhất và đánh dấu cũ khi làm mới lỗi.
- Chuẩn hóa token và cost từ JSON stream Claude/Codex. Đọc tăng dần các log cục bộ tương ứng, xử lý xoay log và chống đếm trùng.
- Lưu theo định danh bản ghi nguồn. Khi stream và log cùng mô tả một lần dùng, đối soát trước khi cộng.
- Cooldown dùng `Retry-After` hoặc khoảng chờ cấu hình khi thiếu header. Snapshot phân biệt giá trị quan sát được và dữ liệu chưa biết.

## STRIDE

| Nhóm | Biện pháp |
| --- | --- |
| Giả mạo | Mật khẩu Argon2id, TOTP, session ngẫu nhiên, thu hồi toàn bộ session khi đăng xuất mọi thiết bị. |
| Sửa đổi | Kiểm tra Origin và CSRF. Resolve đường dẫn thật, xác thực cwd thuộc Project allowlist `/mnt/disk1/Workspace/*` và chặn symlink thoát phạm vi. |
| Chối bỏ | Ghi kết quả đăng nhập, chuyển CLI và hủy lượt theo mã định danh. Không ghi mật khẩu, seed TOTP hoặc token. |
| Lộ dữ liệu | Cookie HttpOnly, CORS cùng origin, tệp đính kèm chỉ truy cập sau xác thực. Cách ly thư mục trạng thái của các adapter. |
| Từ chối dịch vụ | Khóa sau 5 lần sai, rate-limit theo nguồn, giới hạn upload, thời gian chạy và số tiến trình đồng thời. |
| Nâng quyền | Chạy UID không đặc quyền. Dùng argv, cố định cwd đã xác thực và thực thi quyền RW/RO tại tầng filesystem. |

## Promote-to-Package

- `backend/src/{auth,db,workspace,threads,runner,orchestrator,quota,api}/`
- Chi tiết ánh xạ HomeNas 1:1, Model Selection, Orchestrator Settings & Native Session Attach xem tại [04-orchestrator-and-models.md](file:///mnt/disk1/Workspace/OmniChat/docs/04-orchestrator-and-models.md).
- `frontend/src/{auth,threads,chat,quota,shared}/`
- Mỗi tệp tối đa 150 dòng và mỗi thư mục tối đa 10 tệp.
- Khi mô-đun vượt giới hạn, tách theo trách nhiệm thành thư mục con và giữ điểm vào công khai hiện có.
