# Tích hợp & Trải nghiệm Giao diện (`06-integrations-and-ui.md`)

## 1. Smart Draft Home & Vị trí thư mục
- **Không tạo thread rỗng:** Bấm vào tên Project ở [ProjectTree.tsx](../frontend/src/sidebar/ProjectTree.tsx), nút `+` hoặc `+ Cuộc trò chuyện mới` chỉ gọi `startDraft(wsId)` ([useThreadController.ts](../frontend/src/useThreadController.ts)), giữ `activeThreadId = null`. Chỉ khi gửi tin nhắn đầu tiên mới tạo record trong SQLite (`ensureThreadForSend`).
- **Thừa hưởng ngữ cảnh:** Ở màn hình nháp, `ThreadContextBar` hiển thị đầy đủ `Vai trò`, `Kỹ năng`, và nút `Kanboard` của đúng dự án đang chọn.
- **Thanh vị trí thư mục:** [Composer.tsx](../frontend/src/composer/Composer.tsx) hiển thị dải `.composer-loc` ngay trên ô nhập liệu (đổi nhanh Workspace khi nháp, chỉ đọc khi đã vào thread), với `--col-w: 860px` và hàng điều khiển `.controls` cố định 1 dòng (`#attach-btn` + `#send-btn` neo bên phải).
- **Badge chế độ:** Dùng class `.mode-plan`, `.mode-edit`, `.mode-auto`, `.mode-turbo` ([modeFlags.ts](../frontend/src/shared/modeFlags.ts)) để tránh đụng `.m-auto` của Tailwind.

## 2. Menu `/` theo nhóm & Built-in CLI Commands
- Backend [slash/mod.rs](../backend/src/workspace/slash/mod.rs) và [builtins.rs](../backend/src/workspace/slash/builtins.rs) tổng hợp:
  1. Built-in CLI commands (`agy`: `/plan`, `/swarm`, `/grill-me`, `/compact`…; `claude`: `/plan`, `/compact`, `/review`, `/usage`…; `codex`: `/compact`, `/diff`, `/review`, `/status`…) lọc theo CLI đang chọn (hoặc gộp ở `Auto`).
  2. Skills/Commands/Workflows cục bộ của Workspace (`ws`), 3 CLI (`/root/.gemini`, `/root/.claude`, `/root/.codex`), và `CATALOG.md` (`shared` gom nhóm `arch`, `backend`, `frontend`, `qa`, `security`, `devops`, `docs`, `ai`).
- Frontend [slashGroups.ts](../frontend/src/composer/slashGroups.ts) & [useSlashMenu.ts](../frontend/src/composer/useSlashMenu.ts): gõ `/` mặc định hiện **Help các nhóm**; chọn nhóm hoặc gõ `/<nhóm>` để lọc nhanh (`↑`/`↓`/`Tab`/`Enter`/`Esc`). Khi gửi prompt có `/<skill>`, `handshake.rs` tự tiêm `[Slash Skills]` trỏ tới `SKILL.md`.

## 3. Hỏi–Trả lời tương tác (`QuestionCard`)
- [question.rs](../backend/src/runner/question.rs) bắt `AskUserQuestion`, `ask_question`, hoặc `[CASCADE_QUESTION]{...}[/CASCADE_QUESTION]` → phát SSE `"question"` và lưu tag vào `messages.content` để giữ trạng thái sau F5.
- [QuestionCard.tsx](../frontend/src/chat/widgets/QuestionCard.tsx) dựng thẻ chọn 1 (`radio`) hoặc nhiều (`checkbox`) + ô `"Khác..."`; bấm **Gửi câu trả lời** sẽ gửi lượt tiếp theo và tự resume đúng `native_session_id` của CLI vừa hỏi.

## 4. Kanboard (`:8085`) & Trình đọc File tối ưu Disk 1
- **Kanboard:** [kanboard.rs](../backend/src/workspace/kanboard.rs) đọc cấu hình từ env hoặc `<DATA_DIR>/kanboard.json` (không lộ token vào Git); [KanboardDrawer.tsx](../frontend/src/topbar/KanboardDrawer.tsx) hiển thị bảng **cột dọc song song** (`Backlog | Ready | Work in progress | Done`), hỗ trợ tạo/sửa/chuyển cột/comment và nút **Giao cho CLI**.
  - Mỗi Project khai `kanboard_project_id` trong `project.yaml` của nó.
- **Trình đọc File:** [markdown.ts](../frontend/src/shared/markdown.ts) đánh dấu link `file://`, `<WORKSPACE_ROOT>/`, `/root/.gemini/` (`data-file-link`); click mở [FileViewerModal.tsx](../frontend/src/chat/widgets/FileViewerModal.tsx) (render Markdown, Code + số dòng + highlight `#L10-L20`, hoặc xem ảnh) với giới hạn Read-Only `256 KB / 1500 dòng` tại [file_reader.rs](../backend/src/workspace/file_reader.rs).

## 5. Nguồn kiến thức (kit)
- Kit là thư mục `CASCADE_SHARED_DIR` (mặc định `<WORKSPACE_ROOT>/shared`): luật, skill, mẫu, tool dùng chung. Kit phải nằm trong một repo git; trên NAS là `cascade/kit`, liên kết tới `HomeNas/shared`, nên repo HomeNas vẫn là nguồn duy nhất.
- Bản cài mới: [kit-init.sh](../backend/scripts/kit-init.sh) chạy lúc khởi động, chỉ khi chưa có kit. Có `CASCADE_KIT_REPO` thì clone (kèm `CASCADE_KIT_SUBDIR` thì clone vào `.cascade-kit` rồi liên kết thư mục con); không thì chép `seed/shared` và `git init`. Kit không có remote thì trang không fetch, commit chỉ trên máy.
- Thư viện kit ([kit/library.rs](../backend/src/kit/library.rs), `GET /api/kit/library`): 11 vai trò (mở `templates/DEV_TEAM_RULES.md`), skill từ `CATALOG.md` kèm cờ có `SKILL.md` hay không, luật là `templates/*.md` và `memory/USER.md` (không hiện `HOST.md`).
- [kit/mod.rs](../backend/src/kit/mod.rs) đọc trạng thái (fetch, số commit lệch, tệp sắp đổi, tệp đang sửa). [kit/actions.rs](../backend/src/kit/actions.rs) cập nhật bằng `merge --ff-only`: từ chối khi hai bên rẽ nhánh hoặc khi tệp đang sửa trùng tệp sắp đổi. Commit chỉ lấy tệp trong kit, chặn `git/`, `.env*`, `credentials`, `memory/HOST.md` (cấu hình máy), rồi đẩy lên.
- API: `GET /api/kit/status?fetch=true`, `POST /api/kit/update`, `POST /api/kit/commit {message}`. Giao diện: nút sách ở chân sidebar ([KitPage.tsx](../frontend/src/kit/KitPage.tsx)).
- **Luật trong từng dự án** (`.agents/`, `.claude/`, `.codex/`, `.mcp.json`) là bản sinh từ kit, không dùng symlink để CLI nào cũng đọc được. [kit/projects.rs](../backend/src/kit/projects.rs) gọi tool của kit `tools/project_loader/cli_bridge.py --sync-all <WORKSPACE_ROOT> [--check]` (bằng `python3`, đổi qua `CASCADE_PYTHON`). Tool chỉ ghi tệp sinh ra, không đụng `AGENTS.md` hay `CLAUDE.md`/`GEMINI.md` riêng của dự án. Kit không có tool này thì trang báo chưa hỗ trợ.
- API: `GET /api/kit/projects` (liệt kê tệp lệch), `POST /api/kit/projects/sync`. `POST /api/kit/update` tự đồng bộ sau khi kéo commit mới và trả kèm `sync` hoặc `sync_error`.
- Đăng nhập CLI ([cli_auth](../backend/src/cli_auth/mod.rs)): `GET /api/cli/auth` gọi `claude auth status --json`, `codex login status`, `agy login --status` (nhớ 60 giây, không giữ email hay token). `POST /api/cli/auth/codex/login` chạy `codex login --device-auth` và trả URL, mã; cần `confirm` khi đang đăng nhập, từ chối khi có lượt codex đang chạy. Lượt gửi tin gọi `keep_logged_in`: chọn tay CLI chưa đăng nhập thì báo lỗi, Tự động thì bỏ qua. Căn cứ điều khoản: `.ai/REPORT-tos-cli.html` (chỉ có trên NAS).
- Terminal web ([terminal](../backend/src/terminal/mod.rs)): cài đặt ở `data_dir/terminal.json`, nhật ký ở `data_dir/terminal-audit.log` (không ghi nội dung). `POST /api/terminal/settings` (bật hoặc mở Shell đầy đủ cần `totp`; `open` cấp vé luôn), `POST /api/terminal/ticket` (TOTP, vé một lần 60 giây), `GET /api/terminal/ws?ticket=` (kiểm phiên, Origin, vé; PTY qua `posix_openpt`), `POST /api/terminal/close`. Chế độ `login` chạy `cascade-login-menu`, `shell` chạy `bash -l`; biến `CASCADE_MASTER_KEY` không vào terminal.
