# Changelog — Cascade

Mỗi phiên bản phải có một mục ở đây trước khi deploy. Giờ ghi theo giờ Việt Nam.

## [0.20.6] — 24/12/2026
- **Cổng giao diện & Ảnh nghiệm thu trong `[Cascade Context]`:** thêm `UI_GATE_HINT` tại `session/header.rs` nhắc bắt buộc trình mockup (MCP `stitch` hoặc prototype HTML trong `.ai/PLAN-*.html`) trước khi code UI, và chụp ảnh thực tế bằng Playwright nhúng vào `.ai/REPORT-*.html` sau khi xong UI (`orphan_sessions.rs` kiểm chứng); đồng bộ `scaffold.py`.

## [0.20.5] — 23/12/2026
- **Nhắc `crew_propose` (Lean Crew) trong `[Cascade Context]`:** cập nhật `ORCH_HINT` tại `session/header.rs` để Lead chủ động đánh giá và gọi `crew_propose` khi kế hoạch có `≥2` mảng độc lập (QA/docs gói `light`, chờ PO duyệt trước khi thực thi), kèm kiểm thử `orphan_sessions.rs`.
- **Tự ghi bình luận Kanboard khi Bàn tròn `done` / `merge`:** `crew.rs` (`approve`) và `crew_merge.rs` (`merge`) tự gọi `kanboard::add_comment` nền (không chặn phản hồi HTTP) khi thread gắn thẻ Kanboard.
- **Bố cục Bàn tròn `>8` ghế:** `crewModel.ts` (`tableFor`) và `CrewCircleSvg.tsx` nới elip lên `152×82` và kẹp nhãn 7 ký tự khi trên 8 ghế để tránh sát thẻ tên; thêm unit test 10 ghế.
- **Kit `dev-reporter` (`Claire`):** bổ sung vai trò `dev-reporter` (báo cáo HTML `html-report`, trọng số quota `1.0`) vào `shared/templates/DEV_TEAM_RULES.md`.

## [0.20.4] — 23/12/2026
- **Bộ đếm Usage thời gian thực trong Bàn tròn:** thêm `crew_repo/usage.rs` gộp `usage` (`runs`, `input_tokens`, `output_tokens`, `cost_usd`, `by_cli`) vào `CrewSnapshot` (0 migration DB, 0 request thêm), và thanh `CrewUsageBar.tsx` đặt trên `CrewCircleSvg` (chi phí USD chỉ hiện khi `>0`, tỷ trọng màu CLI, cập nhật mỗi 3s).

## [0.20.3] — 23/12/2026
- **Animation Bàn tròn chuẩn Intel N200 & Sửa tràn chữ:** nâng cấp `CrewCircleSvg.tsx`, `crewModel.ts` và `crew.css` (`viewBox="0 0 420 255"`, avatar 2 ký tự trong ghế, thẻ pill tên/trạng thái bên dưới hết tràn viền, nhãn luồng né mũi tên, vòng quỹ đạo/nhịp thở dịu khi idle, 2 vòng ripple + 3 chấm thinking + ≤2 hạt `animateMotion` khi active, `prefers-reduced-motion`; 0 JS timer, 0 blur filter).

## [0.20.2] — 23/12/2026
- **Role `dev-reporter` (`Claire`) cho Bàn tròn:** thêm ánh xạ `reporter / dev-reporter → Claire` tại `crew_repo/models.rs` (trọng số quota `1.0`), `crewModel.ts` và test `crew_flow.rs`.
- **Report Studio (kho `shared`):** liên kết 4 mẫu báo cáo mới (`dashboard`, `before_after`, `timeline`, `scorecard`), kho snippet SVG và tool `suggest.py` chống lặp mẫu/màu accent.

## [0.20.1] — 23/12/2026
- **MCP Bàn tròn & Lean Crew:** thêm `/internal/crew/{propose,send,member,status}` (`x-internal-token`), 3 MCP tools (`crew_propose`, `crew_send` cắt gói P2P `≤ 1.5KB` + trần 2 vòng, `crew_status`), và `est_quota_pct` cảnh báo vàng nếu `>15%` trên `CrewPlanCard`.
- **Tích hợp 2 chiều Bàn tròn ↔ Kanboard & Gộp nhánh:** `GET /api/kanboard/tasks` trả `crew_summaries` hiện chip trên `TaskCard`/`TaskDetailPanel`, thêm nút **▶ Chạy bằng Bàn tròn**, và API `POST /api/threads/:id/crew/merge` + nút **Gộp nhánh** trong `CrewPane`.
- **Chống phình task Kanboard:** cột `Done`/`Cancel` mặc định hiện 10 thẻ mới nhất + *Xem thêm (N)*, thêm ô tìm kiếm & bộ lọc (*Tất cả / Ẩn Phát hành / Có Bàn tròn*); `scripts/release_notes.py` gom bình luận theo nhánh minor (`0.20.x`) thay vì đẻ thẻ patch mới.

## [0.20.0] — 23/12/2026
- **Bàn tròn (Crew) v3 — Backend & API:** thêm 3 bảng SQLite (`crew_sessions`, `crew_members`, `crew_messages` tại `db/schema/crew.rs`), ánh xạ tên tiếng Anh cố định theo role (`Arthur`, `Sofia`, `Marcus`, `Elena`, `Devon`, `Lucas`, `Noah`), 5 endpoint `/api/threads/:id/crew…` và trần trao đổi chéo 2 vòng tự leo thang lên `Arthur`.
- **Tab “Bàn tròn” trong OverviewHost:** sơ đồ SVG động tích hợp Pipeline có mũi tên định hướng chảy đúng chiều gửi → nhận, legend màu CLI ở góc, ghế đang chạy phát sáng / tạm nghỉ mờ dịu, khung LIVE LOG & THINKING gọn 1 dòng/mục và thẻ Kế hoạch phân bổ duyệt trước khi chạy.

## [0.19.2] — 23/12/2026
- **Đọc Skill, Agent & Luật 2 cột tại chỗ:** tách `KitPage` thành 2 sub-tab (*Thư viện & Đọc tại chỗ*, *Đồng bộ Git & Dự án*); danh sách trái + khung đọc `KitReader` (`FilePane`) bên phải cuộn độc lập, mở liên kết tệp nội bộ ngay tại chỗ kèm nút **← Quay lại** (không còn văng sang tab Chat).

## [0.19.1] — 23/12/2026
- **Trang Quản trị 3 tab & Dọn nút trùng:** gộp `Cài đặt AI`, `Hội thoại & Lưu trữ`, `Nguồn kiến thức` thành `AdminView` toàn màn hình trên `AppRail`; gỡ nút Tổng quan trùng ở `Topbar` và rút gọn menu Chủ Workspace chỉ còn Đăng xuất.
- **Sửa hiển thị ảnh đính kèm khi gửi:** gắn metadata `attachments` từ `Composer` vào tin nhắn tạm trong `useChatStream` (`optimisticTurn`) để ảnh hiện ngay trên khung chat.

## [0.19.0] — 23/12/2026
- **App Rail 44px & Bố cục điều hướng mới:** thêm thanh rail bên trái gồm 4 mục (*Chat, Bảng việc, Tổng quan, Cài đặt*), giữ nguyên bảng màu `DESIGN.md` và hỗ trợ chuyển view mượt mà không mất stream đang chạy.
- **Bảng việc Kanboard toàn màn hình & Liên kết 2 chiều:** tách `KanboardView` dạng cột ngang + panel chi tiết trượt bên phải; lưu `kanboard_task_id` và `kanboard_project_id` trong SQLite (`threads`) để hiển thị chip Thread trên thẻ Kanboard, badge `KB #id` trên topbar Chat, và nút **▶ Chạy thẻ này** tự tạo Thread gắn thẻ và gửi lượt đầu.

## [0.18.2] — 23/12/2026
- **Giữ nguyên tên gốc khi rollover:** bỏ hậu tố `(phần N)` tăng dần ở `session::title::next_part`, tự cắt bỏ `(phần N)` hoặc `(Tiếp nối)` nếu thread cũ đang có sẵn.

## [0.18.1] — 22/12/2026
- **Popover ngữ cảnh theo giới hạn từng phiên:** backend (`context_size.rs` / `limits.rs`) trả thêm `remind_limit` trong `with_levels`/`levels` theo model và chế độ `%` hoặc thủ công; `ThreadContextPopover` dùng `remind_limit` để vẽ lại thanh tiến độ và hiển thị `đã_dùng/giới_hạn`.
- **Dọn cảnh báo import Biome:** sắp xếp lại thứ tự import tại `App.tsx`, `OrchestratorModal.tsx` và `ContextGuardEditor.tsx`.

## [0.18.0] — 22/12/2026
- **Bảo vệ ngữ cảnh thích ứng theo cửa sổ model:** thêm `remind_pct` (mặc định `70%`, tự quy đổi `200K → 140K` và `1M → 700K` token), ẩn các ô nhập K token thủ công vào mục **Nâng cao** để ghi đè khi cần (`manual_remind`).
- **6 nhóm công việc & Gợi ý xoay CLI/model:** thêm bảng `task_routes` (*Kiến trúc & Kế hoạch, Code Backend/API, Code UI/Frontend, QA/Test/Fix bug, Review & Bảo mật, Tài liệu & Nghiên cứu*) với `Tier` mặc định, thứ tự xoay CLI riêng, ngưỡng xoay quota (`quota_rotate_pct`, mặc định `85%`) và nút **Áp dụng gợi ý chuẩn**.
- **Điều phối chủ động & Budget đầy đủ (Gói + % + Usage):** thêm internal endpoint `/internal/cli_budget` và MCP tool `get_cli_budget` trả `plan_type`, % quota 5h/tuần, usage 24h; nâng cấp `router.rs` tính headroom theo trọng số gói (tránh đẩy việc nặng vào gói `free`) và `delegate.rs` hỗ trợ `cli="auto"`, `tier`, `task_group`; `header.rs` ràng buộc agent chính ở workspace đọc budget và điều phối việc vừa/lớn.

## [0.17.0] — 22/12/2026
- **Bảng ngữ cảnh dạng Popover cho riêng từng đoạn chat:** bấm viên CLI trên thanh trên cùng để xem toàn bộ CLI đang gắn, số lượt, thanh tiến độ token và tự chọn hành động. Bỏ banner cảnh báo và banner phiên nguội chiếm chỗ; khi chạm ngưỡng chỉ đổi màu nhẹ trên viên CLI.
- **Nén tại chỗ (`/compact`) thay vì ép Wrap-up:** thêm `POST /api/threads/:id/compact` giữ nguyên chat, worktree và mạch làm việc. Đã kiểm chứng thực tế: `claude 2.1.355` nén được và giữ nguyên `session_id`; `codex 0.179.0` coi `/compact` là tin nhắn thường và `agy` chưa có cờ nén headless nên UI khóa nút kèm lý do ngắn.
- **Chat mới (0 token):** thêm `zero_cost` vào `POST /api/threads/:id/rollover` để tạo chat mới ngay bằng `handoff_prompt::fallback()` từ SQLite và `git status`, không gọi lại LLM. Wrap-up AI kiểu cũ chuyển thành tùy chọn phụ.
- **Đo token ngữ cảnh cho `agy`:** đọc dòng `PLANNER_RESPONSE` cuối cùng trong `transcript.jsonl` (`input_tokens + cache_read_tokens`), rơi an toàn về `None` nếu lỗi. Thêm mức nhắc `remind_tokens.agy` (mặc định 400 nghìn).
- **Không tự cắt mạch mặc định:** đổi mặc định `auto_wrap_up` sang `false` (giữ nguyên giá trị người dùng cũ đã lưu). Nghỉ trên 1 giờ chỉ hiện ghi chú thông tin nhỏ trong popover, không ép mở chat mới.

## [0.16.0] — 22/12/2026
- **Số lượt là giới hạn duy nhất để cảnh báo và tự Wrap-up**, đúng con số đặt ở Cài đặt › Bảo vệ ngữ cảnh. Bỏ ngưỡng 150/200 nghìn token tự áp dụng từ 0.15.0 (claude bị coi là đầy sau vài lượt) và ngưỡng MB chưa từng có tác dụng.
- **Token chỉ để nhắc, chỉnh riêng từng CLI:** mặc định claude 400 nghìn, codex 300 nghìn, đặt 0 để tắt. Dùng nhiều CLI trong một chat thì mỗi phiên tính riêng, không cộng dồn. Codex nay đo được ngữ cảnh từ tệp phiên; agy chưa đo được nên chỉ đếm lượt. Ngưỡng token đã đặt ở 0.15 không được chuyển sang, cần đặt lại nếu muốn khác mặc định.
- **Thanh trên chat** hiện "10/30 lượt" và số token cho từng CLI, đổi vàng đúng mốc bạn đặt. Cảnh báo do máy chủ tính nên tải lại trang vẫn còn, đổi cài đặt là thấy ngay.
- **Tự Wrap-up chỉ chạy ngay sau khi một lượt vừa xong:** mở lại chat cũ, hạ giới hạn hay bật công tắc không làm chat tự nhảy.
- Sửa đếm lượt: gắn phiên khác hoặc CLI mở phiên mới thì đếm lại từ 0; hoàn tác khi giữ phiên chỉ trừ lượt của đúng CLI đó (trước đây gán tổng lượt của cả chat cho mọi CLI).

## [0.15.1] — 22/12/2026
- **Hết gửi lặp tin nhắn:** yêu cầu của bạn chỉ đến CLI một lần. Trước đây tin vừa gửi còn bị kèm vào phần tóm tắt và ghi nhầm là "từ CLI khác". Không có gì mới thì CLI nhận nguyên văn tin của bạn; áp dụng cho cả việc giao giữa các chat.
- **Đổi CLI nhận đủ hơn:** xét 40 tin gần nhất thay vì 16. CLI bị hết lượt giữa chừng sẽ thấy câu trả lời mà CLI khác viết thay. Tóm tắt và prompt Wrap-up bỏ phần suy nghĩ nội bộ, chỉ giữ câu trả lời.
- **Hết hội thoại agy tạo đôi:** thêm `POST /internal/sessions/report` để bộ giao việc báo hội thoại nó vừa mở. Cascade gắn vào chat cùng vai trò chưa có phiên, hoặc tạo chat nếu dự án chưa có chat nào; không bao giờ ghi đè phiên đang gắn.

## [0.15.0] — 22/12/2026
- **Đo đúng ngữ cảnh của claude:** lấy số token model đọc ở lần gọi gần nhất, thay cho đoán theo số lượt. Từ 150 nghìn token thì cảnh báo, từ 200 nghìn thì tự Wrap-up ngay sau lượt (chỉnh ở Cài đặt › Bảo vệ ngữ cảnh). Thanh trên chat hiện "Ngữ cảnh 332 nghìn/200 nghìn token". agy và codex vẫn đếm lượt vì không trả số đo dùng được.
- **Nhắc khi phiên đã nguội:** phiên claude trên 100 nghìn token mà nghỉ quá 1 giờ thì hiện số token sẽ phải nạp lại, kèm nút "Mở chat mới" (dùng tóm tắt tự động, không gọi lại phiên cũ).
- **Giao việc vào đúng chat:** thêm `GET /internal/sessions/current` để bộ giao việc hỏi phiên đang dùng theo dự án, vai trò, CLI. Tìm thread theo vai trò hiểu tên tắt (`lead`, `main`, `media`, `nasops`) và ưu tiên chat tiếp nối hơn chat đã Wrap-up.
- **Quản lý hội thoại CLI** tách "Hiện tại" và "Cộng dồn"; phiên không còn chat nào dùng mang nhãn "Đã thay thế". Lúc khởi động, Cascade điền ngữ cảnh cho phiên claude cũ và bỏ dòng sổ trỏ tới phiên không còn trên đĩa.
- Sửa màu cảnh báo của viên ngữ cảnh và viền thừa quanh nút `.btn.outline` (trùng tên với tiện ích của Tailwind).

## [0.14.2] — 22/12/2026
- Dọn nốt các mục audit còn báo, không đổi giao diện: tách dòng viết dồn trong `App.tsx` và `layout.css`; đưa `overview.css`, `updates.css` về thư mục tính năng để `styles/` còn 10 tệp (thứ tự nạp giữ nguyên).

## [0.14.1] — 22/12/2026
- Dọn cấu trúc frontend, không đổi giao diện hay API: tách `settings/editorShared.ts` để bỏ import vòng giữa `ContextGuardEditor` và `RoleRouteEditor`; chuyển chữ của trang Cài đặt sang `settings/text.ts` để `shared/vi.ts` về dưới 150 dòng.
- Chuyển changelog bản 0.5–0.7 sang `docs/changelog-0.5-0.7.md`.

## [0.14.0] — 22/12/2026
- **Tự quét model cho cả 3 CLI**, không cần token và không tốn lượt gọi: claude đọc id `claude-<dòng>-x-y` trong tệp chạy của bản cài Claude Code (mỗi dòng giữ 2 bản mới nhất, kèm alias `fable`/`opus`/`sonnet`/`haiku`; quét lỗi thì dùng danh sách dự phòng). codex bỏ model `visibility: "hide"`, lấy `display_name` và mức effort riêng từng model. Quét lại ngay khi agy, Claude Code hay cache codex đổi, và tự quét nền mỗi 6 giờ.
- **Model đã bị bỏ:** khi định tuyến, model không còn trong danh mục được tạm thay bằng bản mới nhất cùng dòng; nhóm 3P của agy luôn dùng Claude mới nhất. Cài đặt › Tầng Model hiện giờ quét gần nhất (giờ VN), số model mỗi CLI và các tầng lệch kèm nút "Áp dụng". Cài đặt chỉ đổi khi bấm Áp dụng rồi Lưu.
- Đổi mặc định codex các tầng Cân bằng/Sâu/Điều phối từ `gpt-6.1-sol`/`gpt-6.2-astra`/`gpt-6.3-astra` (đã bị bỏ) sang `gpt-6-luna`. Gom mã danh mục vào `backend/src/workspace/models/` (agy, claude, codex, cache, stale).

## [0.13.4] — 22/12/2026
- Cập nhật danh mục model `claude` (trước đây ghi cứng tới Opus/Sonnet 5.5 nên không thấy bản mới): thêm alias `fable`, id cụ thể `claude-opus-5-6`, `claude-sonnet-5-6`, `claude-haiku-5-5`, `claude-fable-5-2`; giữ `claude-opus-5-5` để không vỡ cấu hình cũ. Mở đủ mức effort `xhigh`/`max` mà Claude Code hỗ trợ.

## [0.13.3] — 21/12/2026
- Chống phình tệp WAL của SQLite (PA 1): đặt `PRAGMA journal_size_limit = 8388608` (8 MB) và chạy `PRAGMA wal_checkpoint(TRUNCATE)` khi mở DB cùng helper `Db::checkpoint_sync()`. Giữ nguyên 2 bản rollback CLI (714 MB) và `app-server-daemon` (950 MB).

## [0.13.2] — 21/12/2026
- Thiết kế lại **Nguồn kiến thức** (`KitPage`) sang Dashboard 2 cột (`max-width: 1120px`): thêm 4 thẻ KPI (Git, Sửa cục bộ, Dự án đồng bộ, Thư viện kit), danh sách dự án có badge `Chuẩn`/`Lệch`, và thư viện Agent/Skill/Luật dạng lưới thẻ 2 cột dễ quét nhanh.
- Thiết kế lại **Quản lý hội thoại CLI** (`StoragePage`) sang Dashboard: thêm thanh tỷ trọng dung lượng theo từng CLI, thẻ CLI (`agy`/`claude`/`codex`) bấm lọc nhanh, ô tìm kiếm theo tên/ID/dự án, nút bỏ chọn và pill trạng thái màu ngữ nghĩa.

## [0.13.1] — 21/12/2026
- Sửa lỗi workflow GitHub Actions Desktop (`v0.13.0`): tách bước cài `frontend`/`desktop` bằng `working-directory` riêng (tương thích PowerShell Windows) và sửa bước sinh icon Tauri (`working-directory: desktop`, `-o src-tauri/icons`).

## [0.13.0] — 21/12/2026
- Xử lý toàn bộ 4 lưu ý kiến trúc từ `REPORT-kien-truc-he-thong.html` (đóng nợ kỹ thuật `#109`):
  - Chuẩn hóa RFC 8089 `file://` URI cho cả Windows (`\\?\D:\...` → `file:///D:/...`) và Unix trong `backend/src/runner/agy_project.rs` kèm unit test.
  - Tách 5 thư mục vượt 10 tệp mã về `≤ 10` tệp (`backend/src/api/`, `backend/src/db/`, `frontend/src/api/`, `frontend/src/overview/`, `frontend/src/shared/`).
  - Thêm kiểm thử `frontend/tests/diffParse.test.mjs` và script `npm test` (`node --test`).
  - Hỗ trợ **ConPTY Windows** cho terminal web qua `portable-pty` (`#[cfg(windows)]` tại `backend/src/terminal/win_relay.rs`).
  - Thêm cấu hình **code-signing có điều kiện** (Apple Developer ID & Tauri signing key) trong `.github/workflows/desktop-release.yml`.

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

## [0.11.1] — 21/12/2026
- Gộp tab **Vai trò** (`RoleRouteEditor`) vào mục thu gọn *“Nâng cao: Định tuyến theo vai trò (chỉ chạy khi CLI = Auto)”* trong tab **Điều phối & Ngữ cảnh**; menu Cài đặt gọn còn **5 mục**.
- Tab **Tầng Model**: rút gọn nhãn model trong `<select>` (bỏ hậu tố `(Alias)`… khỏi bị cắt), cân đều chiều cao 3 cột `agy | claude | codex`, và thêm dòng giải thích khi nào bảng được dùng.

## [0.11.0] — 20/12/2026
- Nâng cấp UI Cài đặt sang dạng **Dashboard 2 cột** (rộng `1000px`, cao `88vh`, mobile toàn màn hình `100dvh`): thêm menu dọc bên trái có chấm trạng thái, header & footer cố định có chỉ báo *“Có thay đổi chưa lưu”* và nút **Hoàn tác**.
- Thêm tab **Tổng quan** (mặc định khi mở Cài đặt) với 4 thẻ KPI bấm nhảy thẳng sang mục tương ứng và bảng tổng tiêu hao usage theo CLI.
- Mục **Tầng Model** đổi sang **lưới 3 cột ngang (`agy | claude | codex`)** dễ so sánh, kèm badge usage ở đầu mỗi cột và **bảng chi tiết usage theo CLI & Model** có lọc nhanh.
- Backend bổ sung cột `model` trong `cli_usage_events` (tương thích ngược với 296 bản ghi cũ) và endpoint mới `GET /api/quota/usage`.

## Cũ hơn
- Bản 0.10: `docs/changelog-0.10.md`. Bản 0.8–0.9: xem lịch sử Git. Bản 0.5–0.7: `docs/changelog-0.5-0.7.md`. Bản 0.4: `docs/changelog-0.4.md`. Bản 0.3 trở về trước: `docs/changelog-0.3.md`.
