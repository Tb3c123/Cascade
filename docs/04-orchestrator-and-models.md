# Orchestrator, Discovery 1:1 HomeNas và Model Selection

## 1. Thư mục gốc `<WORKSPACE_ROOT>` & Map 1:1 HomeNas

- `WORKSPACE_ROOT` (biến `CASCADE_WORKSPACE_ROOT`): tự quét động mọi thư mục con có `project.yaml` (bỏ qua `.git`, `shared`).
- Luồng gắn Workspace được truyền `--add-dir <WORKSPACE_ROOT>/shared` (chỉ đọc) để dùng chung `DEV_TEAM_RULES.md`, `USER.md` và `CATALOG.md`.
- Bốn phạm vi làm việc:
  1. **Dự án `HomeNas` (có `departments:` trong `project.yaml`):** map 1:1 các nhân sự vận hành (`director`, `dept-nas-ops`, `dept-media`, `tech-secretary` và vai trò mới thêm qua `setup_home`).
  2. **Dự án phần mềm (`shared_rules: DEV_TEAM_RULES.md`):** map 1:1 đội **11 Micro-Agents** (`dev-pm-lead`, `dev-ba`, `dev-ux-ui`, `dev-architect`, `dev-backend`, `dev-frontend`, `dev-refactor`, `dev-qa-tester`, `dev-security-reviewer`, `dev-devops`, `dev-docs-curator`).
  3. **`__root__` (`<WORKSPACE_ROOT>`):** điều phối liên dự án với vai trò `director`.
  4. **Chat tự do (`workspace_id = null`):** chạy cô lập tại `<DATA_DIR>/sandbox/<thread_id>`.
- **Chống tràn context:** mỗi Thread chỉ gắn tối đa **2 Skill** lazy-load từ `<WORKSPACE_ROOT>/shared/skills/dept-dev/CATALOG.md`; gói định hướng gọn (`<= 300` token) chỉ bơm ở lượt đầu của mỗi native session.

## 2. Nạp danh sách Model thật (`GET /api/models`)

- Cache TTL 10 phút trong bộ nhớ + `POST /api/models/refresh`.
- **`agy`:** chạy `agy models`, gom **Model + Effort** chung (tương tự Claude/Codex), phân loại pool **`gemini`** và **`3p`**; đánh dấu `heavy = true` với `-high`, `-xhigh`, `opus`.
- **`claude`:** danh sách aliases chính chủ (`haiku`, `sonnet`, `opus`) + model đầy đủ (`claude-sonnet-5-5`, `claude-opus-5-5`), hỗ trợ effort `low | medium | high`.
- **`codex`:** đọc `<CODEX_HOME>/models_cache.json` (`models[].slug`), hỗ trợ effort `low | medium | high`.

## 3. Cài đặt Orchestrator & Chiến lược Xoay (`GET/PUT /api/settings/orchestrator`)

- Lưu JSON cấu hình tại bảng `orchestrator_settings` (id = 1):
  - `rotation_order`: mặc định `["agy", "claude", "codex"]`.
  - `use_agy_3p_pool` (`true`) & `gemini_low_threshold_pct` (`20`): khi pool `gemini` của `agy` dưới ngưỡng hoặc gặp `429`, ưu tiên tận dụng pool `3p` trên `agy` trước khi xoay sang `claude` → `codex`.
  - `auto_max_effort`: mặc định `"medium"` (khóa trần `low`/`medium` cho `cli = "auto"` & tác vụ nền; chế độ chọn tay mở toàn bộ model/effort thật và chỉ gắn cảnh báo nhẹ).
  - `tier_map`: bảng ánh xạ 4 bậc (`light`, `balanced`, `deep`, `orchestrator`) sang `(model, effort)` cho từng CLI.
  - `role_routes`: CLI & bậc ưu tiên theo Role (`director`, `dev-pm-lead`, `dev-backend`, `dev-qa-tester`, ...).
  - `context_guard`: `{ "warn_turns": 10, "rollover_turns": 15, "remind_tokens": { "claude": 400000, "codex": 300000 } }` (chỉ số lượt quyết định cảnh báo và Wrap-up; token chỉ nhắc, tính riêng từng CLI, 0 = tắt; agy chưa đo được) & `background_tier` (`"light"`).

## 4. Liên kết Phiên Sẵn Có & Rollover

- `GET /api/native-sessions`: đọc chỉ-đọc `agy conversations list`, `<CLAUDE_HOME>/projects/*/*.jsonl`, `<CODEX_HOME>/sessions/**/*.jsonl`.
- `POST /api/threads/:id/attach-session`: gắn `{ cli, native_id }` với `created_by_app = 0` (cấm xóa khi `DELETE /api/threads/:id?cleanup_native=true`).
- `POST /api/threads/:id/rollover`: sinh `checkpoint.md <= 40` dòng bằng lệnh ephemeral và hỗ trợ **Linked Rollover** (`parent_thread_id`, `checkpoint_summary`) sang thread mới (kèm tùy chọn **Auto Wrap-up**).
- Mở rộng bảng `threads`: `workspace_id`, `agent_role`, `skills_json`, `preferred_cli`, `preferred_tier`, `parent_thread_id`, `checkpoint_summary`; và `thread_cli_sessions`: `turn_count`, `est_bytes`.
