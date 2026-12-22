# API và lược đồ SQLite

## Quy ước lưu trữ

Thời gian trong DB là Unix giây UTC. ID là chuỗi ngẫu nhiên. `auth_config` có một hàng.
Bật `foreign_keys` trên mỗi kết nối. Dấu `;` dưới đây kết thúc câu lệnh SQL.

```sql
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
CREATE TABLE auth_config (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  password_hash TEXT NOT NULL, totp_secret_enc BLOB NOT NULL,
  totp_enabled INTEGER NOT NULL DEFAULT 0 CHECK (totp_enabled IN (0,1)),
  last_totp_step INTEGER, created_at INTEGER NOT NULL
);
CREATE TABLE sessions (
  token_hash TEXT PRIMARY KEY, csrf_hash TEXT NOT NULL,
  stage TEXT NOT NULL CHECK (stage IN ('totp','active')),
  created_at INTEGER NOT NULL, expires_at INTEGER NOT NULL
);
CREATE TABLE login_attempts (
  scope TEXT PRIMARY KEY, failures INTEGER NOT NULL DEFAULT 0 CHECK (failures >= 0),
  window_started_at INTEGER NOT NULL, locked_until INTEGER
);
CREATE TABLE threads (
  id TEXT PRIMARY KEY, title TEXT NOT NULL, workspace_path TEXT,
  execution_mode TEXT NOT NULL DEFAULT 'auto' CHECK (execution_mode IN ('plan','edit','auto','turbo','request')),
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
CREATE TABLE thread_cli_sessions (
  thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  cli TEXT NOT NULL CHECK (cli IN ('agy','claude','codex')), native_id TEXT NOT NULL,
  created_by_app INTEGER NOT NULL CHECK (created_by_app IN (0,1)),
  last_message_seq INTEGER, updated_at INTEGER NOT NULL,
  PRIMARY KEY (thread_id, cli), UNIQUE (cli, native_id)
);
CREATE TABLE messages (
  id TEXT PRIMARY KEY, thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  seq INTEGER NOT NULL, run_id TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('user','assistant')),
  cli TEXT CHECK (cli IN ('agy','claude','codex')), content TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('pending','streaming','complete','cancelled','failed')),
  created_at INTEGER NOT NULL, UNIQUE (thread_id, seq)
);
CREATE UNIQUE INDEX one_active_run_per_thread ON messages(thread_id)
  WHERE role = 'assistant' AND status IN ('pending','streaming');
CREATE TABLE attachments (
  id TEXT PRIMARY KEY, thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  message_seq INTEGER, storage_key TEXT NOT NULL UNIQUE, filename TEXT NOT NULL,
  media_type TEXT NOT NULL, size_bytes INTEGER NOT NULL CHECK (size_bytes BETWEEN 1 AND 10485760),
  created_at INTEGER NOT NULL,
  FOREIGN KEY (thread_id, message_seq) REFERENCES messages(thread_id, seq) ON DELETE CASCADE
);
CREATE INDEX attachments_by_message ON attachments(thread_id, message_seq);
CREATE TABLE quota_snapshots (
  cli TEXT PRIMARY KEY CHECK (cli IN ('agy','claude','codex')),
  observed_at INTEGER, cooldown_until INTEGER, source TEXT, payload_json TEXT
);
CREATE TABLE cli_usage_events (
  id TEXT PRIMARY KEY, cli TEXT NOT NULL CHECK (cli IN ('agy','claude','codex')),
  source TEXT NOT NULL CHECK (source IN ('stream','log')), source_key TEXT NOT NULL,
  message_id TEXT REFERENCES messages(id) ON DELETE SET NULL, observed_at INTEGER NOT NULL,
  input_tokens INTEGER CHECK (input_tokens >= 0), output_tokens INTEGER CHECK (output_tokens >= 0),
  cost_micro_usd INTEGER CHECK (cost_micro_usd >= 0), UNIQUE (cli, source, source_key)
);
CREATE INDEX usage_by_cli_time ON cli_usage_events(cli, observed_at);
```

## Quy ước REST

- Request và response dùng JSON, trừ tải tệp và SSE. Lỗi có dạng `{"error":{"code":"...","message":"..."}}`.
- Route nghiệp vụ yêu cầu cookie phiên `active`. Các phương thức thay đổi trạng thái kiểm tra Origin và CSRF.
- Setup và login kiểm tra Origin cùng yêu cầu JSON. Các thao tác có cookie yêu cầu thêm `X-CSRF-Token`.
- Danh sách phân trang bằng `cursor`, `limit` tối đa 100 và trả `items`, `next_cursor`.
- Hạn chế đồng thời một lượt mỗi Thread. Xóa Thread đang chạy trả `409`. Upload chưa gắn lượt được thu gom khi hết hạn.

## Xác thực và workspace

| Phương thức và đường dẫn | Hợp đồng |
| --- | --- |
| `POST /api/auth/setup` | `{password}` → `201` với `otpauth_uri`, cookie phiên `totp` và CSRF token. Setup chỉ khả dụng trước khi hoàn tất xác thực ban đầu. |
| `POST /api/auth/login` | `{password}` → `200` với cookie phiên `totp` có hạn ngắn và CSRF token. |
| `POST /api/auth/verify-totp` | `{code}` → `200` với cookie phiên `active` và CSRF token mới. Tiêu thụ phiên thử thách, chặn dùng lại bước TOTP đã chấp nhận. |
| `POST /api/auth/logout` | Thu hồi phiên hiện tại, xóa cookie, trả `204`. |
| `POST /api/auth/logout-all` | Thu hồi mọi phiên, xóa cookie hiện tại, trả `204`. |
| `GET /api/auth/me` | Trả trạng thái setup, giai đoạn phiên và CSRF token khi có phiên hợp lệ. |
| `GET /api/workspaces` | Trả các Project cho phép phát hiện trong `<WORKSPACE_ROOT>/` với `id` và `name` để gom nhóm cây Sidebar. |

## Thread, tệp và quota

| Phương thức và đường dẫn | Hợp đồng |
| --- | --- |
| `GET /api/threads` | Danh sách Thread theo lần cập nhật gần nhất. `q` tìm theo tiêu đề và nội dung hội thoại. |
| `POST /api/threads` | `{title, workspace_id?, execution_mode?}` → `201` với Thread mới. Bỏ `workspace_id` để dùng Chat tự do. Mặc định `auto` (`request` trả `501` ở MVP). |
| `GET /api/threads/:id` | Trả thông tin Thread và lượt đang chạy nếu có. |
| `PATCH /api/threads/:id` | `{title?, execution_mode?}` → `200` với Thread cập nhật (`request` trả `501` ở MVP). Mode mới có hiệu lực từ lượt kế tiếp. |
| `DELETE /api/threads/:id` | `?cleanup_native=true` bật dọn session do app tạo. Trả `200` với kết quả xóa Thread và trạng thái dọn theo CLI. |
| `GET /api/threads/:id/messages` | Trả hội thoại phân trang theo `seq` cùng metadata đính kèm. |
| `POST /api/threads/:id/messages` | `{content, cli, attachment_ids?}` → `202` với `run_id`. Tối đa 5 tệp thuộc Thread. Ghi lượt và giữ slot chạy trong cùng giao dịch. |
| `GET /api/threads/:id/stream` | `?run_id=...` → `200 text/event-stream` cho một lượt. |
| `POST /api/threads/:id/stop` | `{run_id}` → `202` khi nhận lệnh hủy, `204` nếu đã kết thúc. Chỉ hủy lượt được nêu. |
| `POST /api/attachments` | `multipart/form-data` gồm `thread_id`, `file` → `201` với metadata. Tối đa 10 MiB mỗi tệp, kiểm tra loại và lưu bằng tên nội bộ. |
| `GET /api/attachments/:id` | Tải tệp sau khi kiểm tra quyền vào Thread. Dùng `Content-Disposition: attachment`. |
| `GET /api/quota` | Trả ba snapshot có `source`, `observed_at`, `stale`, `cooldown_until` và số liệu nếu có. |
| `GET /api/quota/refresh` | Làm mới quota sống 3 CLI (`agy usage`, `claude /usage`, `codex app-server`). |
| `GET /api/slash-items` | Quét 0-token trả lệnh built-in (`agy`/`claude`/`codex`) + skills/workflows (`ws`, 3 CLI, `CATALOG.md`) kèm `group`. |
| `GET/POST/PATCH /api/kanboard/tasks` | Đọc, tạo, sửa, chuyển cột task Kanboard (`:8085`) theo `project_id` (`comments` + `PUT /api/kanboard/config`). |
| `GET /api/files/read`, `/api/files/raw` | Đọc file Read-Only an toàn trong `<WORKSPACE_ROOT>` & `brain` (tối đa `256 KB / 1500 dòng`, chặn `.env`/`.sqlite`). |
- Chi tiết mở rộng cho `orchestrator_settings`, `threads` (`agent_role`, `skills_json`), `/api/models`, `/api/settings/orchestrator` và `/api/native-sessions` xem tại [04-orchestrator-and-models.md](04-orchestrator-and-models.md).
- `GET /api/health` | Trả `200` khi ứng dụng sẵn sàng (kèm `bwrap_ready`) hoặc `503` khi lỗi thành phần bắt buộc. Probe CLI phải ephemeral. |

## SSE

- Mỗi sự kiện có `id` tăng theo lượt, `event` và một đối tượng JSON `data` chứa `run_id`.
- Hỗ trợ `Last-Event-ID` và replay trong bộ đệm hữu hạn. Trả `410` khi đã mất đoạn replay. Client tải lại hội thoại để lấy trạng thái đã lưu.
- Gửi heartbeat bằng SSE comment. `done` và `error` là sự kiện cuối, sau đó đóng luồng.
- Stop hủy nhóm tiến trình, giữ phần trả lời hiện có và phát `done` với trạng thái `cancelled`.

| `event` | Trường bổ sung trong `data` |
| --- | --- |
| `token` | `message_id`, `text` chứa đoạn văn bản mới |
| `tool` | `tool_id`, `name`, `phase`, `summary` đã lọc |
| `question` | `message_id`, `cli`, `question` (`AskUserQuestion` / `ask_question` / `[CASCADE_QUESTION]`) |
| `handoff` | `from_cli`, `to_cli`, `context_messages` |
| `failover` | `from_cli`, `to_cli`, `reason`, `cooldown_until` |
| `usage` | `cli`, `input_tokens`, `output_tokens`, `cost_micro_usd` nếu có |
| `done` | `message_id`, `status` là `complete` hoặc `cancelled` |
| `error` | `message_id`, `code`, `message`, `retryable` |

## Mã lỗi HTTP

- `400` request sai định dạng hoặc thiếu trường. `401` thiếu phiên hợp lệ hoặc sai thông tin xác thực.
- `403` sai Origin/CSRF hoặc workspace bị cấm. `404` không tìm thấy tài nguyên trong phạm vi truy cập.
- `409` xung đột trạng thái. `410` hết khả năng replay. `413` vượt giới hạn tệp. `415` sai kiểu nội dung.
- `429` khóa đăng nhập, vượt rate-limit hoặc CLI đều cooldown trước khi mở luồng. Trả `Retry-After` khi xác định được.
- `500` lỗi nội bộ. `503` dịch vụ chưa sẵn sàng. Sau khi mở SSE, báo lỗi bằng sự kiện `error`.

### API nội bộ cho bộ giao việc (header `X-Internal-Token`)
- `GET /internal/sessions/current?workspace_id&role&cli&exclude`: phiên đang dùng; `found: false` nếu chưa có chat cho vai trò đó.
- `POST /internal/sessions/report` với `workspace_id`, `role`, `cli`, `native_id`, `exclude`: báo hội thoại vừa mở. Trả `linked`, `created`, `thread_id`, hoặc `reason` khi bỏ qua (`occupied`, `running`, `no_role_chat`, `unknown_project`).
