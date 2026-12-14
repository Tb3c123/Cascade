# Tích hợp & Trải nghiệm Giao diện (`06-integrations-and-ui.md`)

## 1. Smart Draft Home & Vị trí thư mục
- **Không tạo thread rỗng:** Bấm vào tên Project ở [ProjectTree.tsx](file:///mnt/disk1/Workspace/OmniChat/frontend/src/sidebar/ProjectTree.tsx), nút `+` hoặc `+ Cuộc trò chuyện mới` chỉ gọi `startDraft(wsId)` ([useThreadController.ts](file:///mnt/disk1/Workspace/OmniChat/frontend/src/useThreadController.ts)), giữ `activeThreadId = null`. Chỉ khi gửi tin nhắn đầu tiên mới tạo record trong SQLite (`ensureThreadForSend`).
- **Thừa hưởng ngữ cảnh:** Ở màn hình nháp, `ThreadContextBar` hiển thị đầy đủ `Vai trò`, `Kỹ năng`, và nút `Kanboard` của đúng dự án đang chọn.
- **Thanh vị trí thư mục:** [Composer.tsx](file:///mnt/disk1/Workspace/OmniChat/frontend/src/composer/Composer.tsx) hiển thị dải `.composer-loc` ngay trên ô nhập liệu (đổi nhanh Workspace khi nháp, chỉ đọc khi đã vào thread), với `--col-w: 860px` và hàng điều khiển `.controls` cố định 1 dòng (`#attach-btn` + `#send-btn` neo bên phải).
- **Badge chế độ:** Dùng class `.mode-plan`, `.mode-edit`, `.mode-auto`, `.mode-turbo` ([modeFlags.ts](file:///mnt/disk1/Workspace/OmniChat/frontend/src/shared/modeFlags.ts)) để tránh đụng `.m-auto` của Tailwind.

## 2. Menu `/` theo nhóm & Built-in CLI Commands
- Backend [slash/mod.rs](file:///mnt/disk1/Workspace/OmniChat/backend/src/workspace/slash/mod.rs) và [builtins.rs](file:///mnt/disk1/Workspace/OmniChat/backend/src/workspace/slash/builtins.rs) tổng hợp:
  1. Built-in CLI commands (`agy`: `/plan`, `/swarm`, `/grill-me`, `/compact`…; `claude`: `/plan`, `/compact`, `/review`, `/usage`…; `codex`: `/compact`, `/diff`, `/review`, `/status`…) lọc theo CLI đang chọn (hoặc gộp ở `Auto`).
  2. Skills/Commands/Workflows cục bộ của Workspace (`ws`), 3 CLI (`/root/.gemini`, `/root/.claude`, `/root/.codex`), và `CATALOG.md` (`shared` gom nhóm `arch`, `backend`, `frontend`, `qa`, `security`, `devops`, `docs`, `ai`).
- Frontend [slashGroups.ts](file:///mnt/disk1/Workspace/OmniChat/frontend/src/composer/slashGroups.ts) & [useSlashMenu.ts](file:///mnt/disk1/Workspace/OmniChat/frontend/src/composer/useSlashMenu.ts): gõ `/` mặc định hiện **Help các nhóm**; chọn nhóm hoặc gõ `/<nhóm>` để lọc nhanh (`↑`/`↓`/`Tab`/`Enter`/`Esc`). Khi gửi prompt có `/<skill>`, `handshake.rs` tự tiêm `[Slash Skills]` trỏ tới `SKILL.md`.

## 3. Hỏi–Trả lời tương tác (`QuestionCard`)
- [question.rs](file:///mnt/disk1/Workspace/OmniChat/backend/src/runner/question.rs) bắt `AskUserQuestion`, `ask_question`, hoặc `[OMNICHAT_QUESTION]{...}[/OMNICHAT_QUESTION]` → phát SSE `"question"` và lưu tag vào `messages.content` để giữ trạng thái sau F5.
- [QuestionCard.tsx](file:///mnt/disk1/Workspace/OmniChat/frontend/src/chat/widgets/QuestionCard.tsx) dựng thẻ chọn 1 (`radio`) hoặc nhiều (`checkbox`) + ô `"Khác..."`; bấm **Gửi câu trả lời** sẽ gửi lượt tiếp theo và tự resume đúng `native_session_id` của CLI vừa hỏi.

## 4. Kanboard (`:8085`) & Trình đọc File tối ưu Disk 1
- **Kanboard:** [kanboard.rs](file:///mnt/disk1/Workspace/OmniChat/backend/src/workspace/kanboard.rs) đọc cấu hình từ env hoặc `/DATA/AppData/omnichat/kanboard.json` (không lộ token vào Git); [KanboardDrawer.tsx](file:///mnt/disk1/Workspace/OmniChat/frontend/src/topbar/KanboardDrawer.tsx) hiển thị bảng **cột dọc song song** (`Backlog | Ready | Work in progress | Done`), hỗ trợ tạo/sửa/chuyển cột/comment và nút **Giao cho CLI**.
  - Các Project đã map: `HomeNas=1`, `HomeNas-Manager=2`, `stochastic-matrix-lab=3`, `OracleAgent=4`, `CareerFlow=5`, `OmniChat=6`.
- **Trình đọc File:** [markdown.ts](file:///mnt/disk1/Workspace/OmniChat/frontend/src/shared/markdown.ts) đánh dấu link `file://`, `/mnt/disk1/`, `/root/.gemini/` (`data-file-link`); click mở [FileViewerModal.tsx](file:///mnt/disk1/Workspace/OmniChat/frontend/src/chat/widgets/FileViewerModal.tsx) (render Markdown, Code + số dòng + highlight `#L10-L20`, hoặc xem ảnh) với giới hạn Read-Only `256 KB / 1500 dòng` tại [file_reader.rs](file:///mnt/disk1/Workspace/OmniChat/backend/src/workspace/file_reader.rs).
