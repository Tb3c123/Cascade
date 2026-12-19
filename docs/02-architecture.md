# Kiến trúc Cascade

## Một container CasaOS

- Backend viết bằng Rust, dùng Axum cho HTTP/SSE, Tokio cho I/O và tiến trình, rusqlite cho SQLite.
- SQLite chạy WAL tại `<DATA_DIR>/cascade.db`. Mở foreign keys trên từng kết nối và cấu hình thời gian chờ khi DB bận.
- Chạy truy vấn rusqlite trên luồng blocking. Dùng `CARGO_TARGET_DIR=/tmp/cargo-target` khi build Rust.
- React/Vite, TypeScript và Tailwind CSS build thành tài nguyên tĩnh. Axum phục vụ frontend và API cùng origin trên cổng 8098.
- `docker-compose.yml` trỏ tới bản cài chung `install/compose.yml`. `casaos-compose.yml` (riêng cho NAS) dùng image đã build và không có `build:`.
- Image chứa sẵn ba binary chính chủ `agy`, `claude`, `codex`. Cố định phiên bản và kiểm tra cờ CLI trên image trước khi phát hành.
- Mount `/DATA/AppData/{antigravity-cli,claude-cli,codex-cli,cascade}` và `<WORKSPACE_ROOT>` tại cùng đường dẫn trong container.
- Cấu hình từng CLI dùng thư mục trạng thái được mount của chính nó. Container không mount `docker.sock` và ứng dụng không đọc hay trích xuất OAuth token.

## Đường đi của một lượt chat

```mermaid
flowchart LR
  UI["UI (Smart Draft / Thread)"] -->|"1. Chọn Project -> startDraft (0 thread rỗng)"| Draft["Màn hình Nháp + ThreadContextBar"]
  Draft -->|"2. Gửi tin đầu -> POST /api/threads"| DB[(SQLite WAL)]
  UI -->|"3. POST /api/threads/:id/messages"| Router["plan_route (Quota + Tier + Role)"]
  Router -->|"Ghi user + assistant(streaming)"| DB
  Router --> Handshake["handshake.rs + context_bridge.rs (MCP 1:1)"]
  Handshake --> Runner["process.rs (agy -p / claude -p / codex exec)"]
  Runner -->|"NDJSON/JSONL -> Token/Tool/Question/Usage"| SSE["RunChannel SSE + Last-Event-ID"]
  SSE -->|"Stream live"| UI
  Runner -->|"Xong lượt -> lưu content + native_session_id"| DB
```

1. **Smart Draft:** Chọn Project ở Sidebar chỉ vào màn hình nháp (`startDraft`); chỉ khi gửi tin đầu tiên mới gọi `POST /api/threads` (không tạo thread rỗng).
2. API xác thực phiên, chuẩn hóa `cwd`, kiểm tra tệp đính kèm và ghi lượt vào SQLite.
3. `plan_route` chọn CLI/Model/Effort; `handshake.rs` tiêm `[Cascade Context]`, `[Slash Skills]`, và `handoff` nếu đổi CLI; `context_bridge.rs` gắn MCP `cascade_context_mcp.py` 1:1 theo Workspace.
4. `process.rs` chạy binary chính chủ trong process group (`setsid`), chuẩn hóa JSON stream thành sự kiện SSE (`token`, `tool`, `question`, `usage`), ghi `native_session_id` và tích lũy usage.
5. Stop hủy độc lập với kết nối SSE, kết thúc nhóm tiến trình và lưu trạng thái `cancelled`. Sau HTTP `429`, Runner cập nhật cooldown và thử CLI kế tiếp nếu chưa có đầu ra hiển thị hay tác dụng phụ.

## Adapter CLI không tương tác

| CLI | Lượt mới | Tiếp tục và tác vụ nền |
| --- | --- | --- |
| agy | `agy -p --output-format stream-json` cùng model và effort `low` hoặc `medium` | Thêm `-r <cid>` khi resume. Tác vụ nền chỉ dùng lệnh không tạo session hoặc chuyển adapter. |
| claude | `claude -p --output-format stream-json -n "[Cascade] <Title>"` | Thêm `-r <session_id>` khi resume. Tác vụ nền dùng `--no-session-persistence`. |
| codex | `codex exec --json --skip-git-repo-check` | Dùng `codex exec resume <thread_id>` với các tùy chọn phù hợp lệnh resume. Tác vụ nền dùng `codex exec --ephemeral`. |

| Mức thực thi | `agy` | `claude` | `codex` |
| --- | --- | --- | --- |
| `plan` (Chỉ đọc) | `--mode plan` | `--permission-mode plan --disallowedTools Edit,Write,Bash` | `--sandbox read-only -c 'approval_policy="never"'` |
| `edit` (Sửa tệp) | `--mode accept-edits` | `--permission-mode acceptEdits --permission-prompts none` | `--sandbox workspace-write --approve-for-me` |
| `auto` *(Mặc định)* | `--mode auto` | `--permission-mode auto` | `--sandbox workspace-write -c 'approval_policy="never"'` |
| `turbo` (Toàn quyền) | `--dangerously-skip-permissions` | `--permission-mode bypassPermissions --dangerously-skip-permissions` | `--dangerously-bypass-approvals-and-sandbox` |

Runner dùng chế độ không tương tác, đóng stdin sau khi truyền prompt và chuẩn hóa `cwd` theo allowlist `<WORKSPACE_ROOT>/*` trong Rust.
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
| Sửa đổi | Kiểm tra Origin và CSRF. Resolve đường dẫn thật, xác thực cwd thuộc Project allowlist `<WORKSPACE_ROOT>/*` và chặn symlink thoát phạm vi. |
| Chối bỏ | Ghi kết quả đăng nhập, chuyển CLI và hủy lượt theo mã định danh. Không ghi mật khẩu, seed TOTP hoặc token. |
| Lộ dữ liệu | Cookie HttpOnly, CORS cùng origin, tệp đính kèm chỉ truy cập sau xác thực. Cách ly thư mục trạng thái của các adapter. |
| Từ chối dịch vụ | Khóa sau 5 lần sai, rate-limit theo nguồn, giới hạn upload, thời gian chạy và số tiến trình đồng thời. |
| Nâng quyền | Chạy UID không đặc quyền. Dùng argv, cố định cwd đã xác thực và thực thi quyền RW/RO tại tầng filesystem. |

## Promote-to-Package

- `backend/src/{auth,db,workspace,runner,orchestrator,session,quota,api}/` (kèm sub-package `api/integrations/`, `workspace/slash/`)
- `session/`: vòng đời phiên CLI gốc của một thread (tên hội thoại, khi nào gửi khối `[Cascade Context]`, lưu mã sớm, gỡ liên kết tới hội thoại đã mất).
- Chi tiết ánh xạ HomeNas 1:1, Model Selection, Orchestrator Settings & Native Session Attach xem tại [04-orchestrator-and-models.md](04-orchestrator-and-models.md); UI, Slash Menu, QuestionCard, Kanboard & FileReader xem tại [06-integrations-and-ui.md](06-integrations-and-ui.md).
- `frontend/src/{auth,chat,composer,settings,sidebar,topbar,shared}/` (kèm `chat/widgets/`)
- Mỗi tệp tối đa 150 dòng và mỗi thư mục tối đa 10 tệp.
- Khi mô-đun vượt giới hạn, tách theo trách nhiệm thành thư mục con và giữ điểm vào công khai hiện có.
