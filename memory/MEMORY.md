# Tier 2 Memory: OmniChat (Max 100 Lines)

## Pinned Facts
- [PINNED] Standalone project (Kanboard Project #0). Max 150 lines/file.

## Learned Observations
- [2026-12-09] Stack chốt: Full Rust (Axum+Tokio+SQLite WAL) + React/Vite TS trên 1 container CasaOS cổng 8098; Argon2id + TOTP 2FA offline; mỗi CLI worker pin 1 session tại .state/runs/worker_sessions.json, tác vụ phụ luôn --no-session-persistence / --ephemeral; lưu ý codex --sandbox gặp lỗi bwrap trong container không có userns.
- [2026-12-09] Chế độ thực thi đồng bộ 4 nấc (execution_mode): plan / edit / auto (mặc định) / turbo ánh xạ chuẩn cờ agy/claude/codex; chừa sẵn enum request cho giao thức 2 chiều sau MVP.
- [2026-12-09] Sidebar trái chuẩn Antigravity: nút + Cuộc trò chuyện mới tạo hội thoại tự do (ws=null) tách riêng ở mục Tự do; mục Dự án gom cây thư mục theo từng Workspace thật với nút + tạo hội thoại theo project và hàng 1 dòng (CLI dot + tên + thời gian).
- [2026-12-09] Track 2A xong (Rust Axum+SQLite WAL, Argon2id+TOTP 2FA, HomeNas 1:1 discovery, Models, Orchestrator settings, Threads/Attach/Attachments): build/test sạch trong Docker omnichat-rust-dev:local với backend mount :ro + CARGO_TARGET_DIR=/tmp/cargo-target và pin encoding_rs=0.8.35 (không giữ Cargo.lock để đạt chuẩn pre_tool_guard).
- [2026-12-09] Track 2B xong: 3 CLI adapters (agy/claude/codex stream-json/NDJSON, process-group setsid+SIGTERM/SIGKILL), SSE RunHub (Last-Event-ID + 410 Gone), Orchestrator (Role+agy-3p Router, Delta Handshake, Safe 429 Failover, Ephemeral Rollover) và Quota Collector sống cho cả 3 CLI.
