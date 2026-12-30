# Changelog — Cascade

Mỗi phiên bản phải có một mục ở đây trước khi deploy. Giờ ghi theo giờ Việt Nam.

## [0.47.2] — 30/12/2026
- **Hotfix luồng Factory — Luôn hiện 2 nhóm Trao đổi & Factory, thread Factory tạo trực tiếp, dữ liệu cũ tự chuyển làn (Kanboard `#206`):**
  - **Backend (`api/thread_create.rs`, `db/schema/factory.rs`, `tests/factory_workflow_0472.rs`):** `POST /api/threads` nhận trường `workflow` (`chat|factory`, mặc định `chat`). Migration idempotent tự chuyển sang `workflow='factory'` các thread cũ đã chạy Factory thật (`active`/`done`, đã có `plan_locked_at`, hoặc có bước `crew_steps`); giữ nguyên phòng Trao đổi đang chờ duyệt (`proposed`).
  - **Sidebar (`sidebar/LaneList.tsx`, `sidebar/useRoomNav.ts`, `tests/laneList.test.mjs`):** bỏ điều kiện ẩn, mọi dự án luôn hiện đủ nhóm **Trao đổi** & **Factory** với trạng thái trống gọn và nút `+ Trao đổi` / `+ Factory` (tạo thẳng thread `workflow: "factory"`); chống bấm đúp; xử lý đúng trạng thái tìm kiếm.
  - **Quy chuẩn QC E2E:** kiểm chứng giao diện trên server Cascade thật với bản sao DB thật (không mock API), chụp cả trạng thái có dữ liệu lẫn trống.

## [0.47.1] — 30/12/2026
- **Nhịp 2/2 Software Factory — Tách 2 nhóm Trao đổi & Factory cho mỗi dự án, Điều lệnh 1 bấm nguyên tử kèm gói chốt ý, Thẻ trạng thái ngược 0-token & Khóa 1 Factory / cây mã (Kanboard `#205`, bám Stitch `screens/e0c0c67ac4994e8d9e677302aa3e1fe2`):**
  - **Backend 2 làn & Điều lệnh nguyên tử (`db/schema/factory.rs`, `db/thread_repo/mod.rs`, `factory/{dispatch,handoff,packet,badge,routes}.rs`, `api/thread_routes.rs`, `session/{bridge,header}.rs`):** thêm cột `threads.workflow` (`chat|factory`) và `crew_sessions.{source_thread_id,source_seq,plan_snapshot_path}`; gắn `factory_badge` vào `GET /api/threads`; thêm `POST /api/threads/:id/factory/dispatch` idempotent, chụp `.ai/PLAN-*.html` vào `CASCADE_DATA_DIR/factory-plans/`, khóa 1 Factory / cây mã (`409 factory_tree_busy`, gợi ý bật worktree) và `GET /api/threads/:id/dispatches`; phân nhánh `ORCH_HINT` giữa phòng Trao đổi và phòng Factory; `session/bridge.rs` giữ nguyên gói điều lệnh `dispatch_*` (không cắt 600 ký tự) và sửa dấu `\` thừa ở `header.rs`.
  - **Sidebar 2 nhóm & Thẻ trạng thái ngược (`sidebar/{LaneList,ProjectTree,ThreadRow,threadList}.*`, `factory/{DispatchGate,DispatchCards,FactoryPill,useDispatch,useDispatchCards,useFactoryLaunch}.*`, `ChatPane.tsx`, `App.tsx`):** mỗi dự án có 2 nhóm **Trao đổi** và **Factory** kèm badge trạng thái; nút **Duyệt & chuyển sang Factory** ở phòng Trao đổi (tự tích worktree khi gặp `409 factory_tree_busy`, rồi chuyển thread và kích Lead chạy); hộp **Factory đã điều từ phòng này** (0 token, chỉ đọc) kèm nút **Mở thread Factory →**.

## [0.47.0] — 30/12/2026
- **Nhịp 1/2 Software Factory thực chiến — Khóa Plan Goal tuần tự từng mốc, Vá 5 lỗ hổng gói Cài đặt, Cưỡng chế QC worker thật (`verify`), Deliver trọn gói & Gộp `SubAgentCard` vào Dock (Kanboard `#203`, bám Stitch `screens/bcc6fe87e74242fb8a92389b7207330f`):**
  - **Plan Goal cố định & Khóa tuần tự từng mốc (`db/schema/factory.rs`, `factory/{plan,plan_lock,internal/milestone}.rs`, `cascade_factory_mcp.py`, `frontend/src/factory/PlanMilestones.tsx`):** thêm 4 cột mở rộng không phá `CHECK` trên `crew_sessions` (`plan_json`, `plan_locked_at`, `crew_json`, `deliver_approved_at`); `factory_propose` bắt buộc có `goal` và `2–10` `milestones` theo thứ tự (`400` nếu thiếu), đóng băng sau khi PO duyệt; thêm tool `factory_milestone` chặn nhảy cóc (`409 Conflict` nếu mốc trước chưa `done`) và khóa nhảy tầng ở `factory/bridge.rs`; hiển thị dải **🔒 Mục tiêu cố định & Checklist mốc** ngay trên sơ đồ 4 tầng của Dock.
  - **Vá 5 lỗ hổng gói Cài đặt (`roles/{mod,resolve,worker}.rs`, `factory/crew.rs`, `delegate*.rs`, `target_dispatch.rs`):** hợp nhất 1 hàm tra vai duy nhất cho Dock, định tuyến và worker (chấm dứt lỗi `dev-qa` chạy nhầm quyền ghi); từ chối rõ ràng vai bị tắt hoặc vai lạ trong phiên Factory thay vì rơi về quyền mặc định; chụp đội hình `crew_json` lúc duyệt; gửi đường dẫn `SKILL.md` vào prompt worker; phiên Factory luôn chạy worker mới không mượn thread cũ.
  - **Cưỡng chế QC worker thật & Action `deliver` trọn gói (`factory/{internal/gate,state,routes}.rs`, `session/header.rs`, `FactoryActions.tsx`, `useFactoryAction.ts`):** `factory_gate(pre_commit)` chặn `409` nếu vòng hiện tại chưa có worker QC thật (`worker_id IS NOT NULL`, quyền `verify`, `done`, `defects=0`) hoặc còn mốc trước Deliver chưa `done`; tách action `deliver` khỏi `done` với nút **"Chốt & Deliver (commit, push, deploy)"** (và `accept` ở `round_limit` mở tầng Deliver, tự khép mốc dở trước Deliver để không lệch trạng thái); đồng bộ `AGENTS.local.md` & `ORCH_HINT`.
  - **Gộp toàn bộ `SubAgentCard` vào ngăn Soi trạm (`StationInspector.tsx`, `StationLivePanel.tsx`, `OtherWorkers.tsx`, `StopWorkerButton.tsx`, `ChatPane.tsx`, `AiBody.tsx`):** tự chọn trạm đang chạy, hiển thị đủ đồng hồ `tabular-nums`, cảnh báo treo, chip Live Skills, đề bài, luồng suy nghĩ/công cụ trực tiếp, chứng cứ QC và nút Dừng riêng ngay trong Dock; ẩn `SubAgentCard` rời dưới khung tin nhắn khi thuộc phiên Factory (chat thường giữ nguyên).

## [0.46.3] — 30/12/2026
- **Dọn triệt để Bàn tròn (Crew) cổ điển, Hợp nhất hoàn toàn sang Software Factory & Vá 3 lỗ hổng nền (Kanboard `#202`):**
  - **Vá 3 lỗ hổng nền Factory & Tách xác thực nội bộ (`internal_auth.rs`, `factory/{internal,internal/step,state}.rs`, `useFactoryAction.ts`):** tách hàm xác thực token nội bộ dùng chung cho `factory/internal.rs`, `schedules.rs` và `delegate.rs`; tự tăng `round_no` trên server khi bước Dev mới chạy sau vòng QC có `defects > 0`; khóa cứng cổng `pre_commit` ở backend (chặn agent tự chốt `done` ở mọi trạng thái); nối nút **"Thêm 1 vòng" (`extend`)** gọi `resume()` để Lead chạy tiếp ngay.
  - **Cầu nối `factory/bridge.rs`, 4 MCP tools `factory_*` & `ORCH_HINT` (`cascade_factory_mcp.py`, `cascade_context_mcp.py`, `cascade_delegate_mcp.py`, `session/header.rs`):** server tự mở/đóng bước dây chuyền theo `delegate_to_cli` (lấy tầng/quyền từ `roles.json`, hỗ trợ bí danh `dev-qa`, chặn `409` khi phiên chưa duyệt); riêng bước QC giữ `running` + đính kèm `step_id` cho Lead khai báo `defects`; tự dọn bước `running` sót thành `interrupted` cuối lượt; thay `crew_*` bằng 4 MCP tools `factory_{propose,step,gate,status}` (chặn `_depth >= 1`) và cập nhật `ORCH_HINT`.
  - **Chuyển nút Gộp nhánh sang tab Review & Tích hợp Kanboard vào Factory (`useWorktreeMerge.ts`, `ReviewMerge.tsx`, `ReviewPane.tsx`, `overview/diff.rs`, `factory/summary.rs`, `workspace/kanboard_notify.rs`, `FactoryChip.tsx`, `useKanboardRunner.ts`):** dùng lại `POST /api/threads/:id/merge` qua hook `useWorktreeMerge` chung với Topbar, đặt nút **Gộp nhánh** trên thanh công cụ Review kèm danh sách tệp xung đột + nút nhờ rebase (`branch` từ `diff.rs`); nâng cấp Kanboard sang `factory_summaries` (`mode='factory'`), bộ lọc *"Có dây chuyền"*, gỡ nút *Chạy bằng Bàn tròn* còn 1 nút chạy chuẩn gắn gợi ý `factory_propose`, giữ bình luận tự động lên Kanboard khi chốt dây chuyền hoặc gộp nhánh.
  - **Dọn sạch ~30 tệp Crew cổ điển (0 migration DB):** xóa toàn bộ `frontend/src/overview/crew/*` (13 tệp), `CrewStatusChip`, `CrewChip`, `backend/src/api/integrations/crew*.rs`, `backend/src/db/crew_repo*`, `cascade_crew_mcp.py`, `reset_working_seats`, `worktree/ops::{worktree_of,target_of}` và 10 tệp test Crew cũ; giữ nguyên `schema/crew.rs` bảo toàn dữ liệu lịch sử và khả năng lùi bản.

## [0.46.2] — 30/12/2026
- **Nhịp 3/3 Software Factory — Industrial Factory Control Dock trong khung Chat, Vòng lặp `Dev ↔ QC` tối đa 3 vòng, Vá R1/R3 & Đồng bộ luật (Kanboard `#201`, bám Stitch `screens/1a0a3b4e2e1544f0bbb037bfc6de1a82` & `screens/20f75023a4b44d00af1668b120b14dc1`):**
  - **Bảng `crew_steps`, Máy trạng thái `Dev ↔ QC` & SSE `factory` có `rev` (`backend/src/db/schema/factory.rs`, `backend/src/factory/*`, `api/chat_routes.rs`, `runner/workers.rs`):** bổ sung bảng `crew_steps` (không dùng SQLite `CHECK`) và các cột mở rộng `rev`/`max_rounds`/`gate`/`stop_reason` trên `crew_sessions`; máy trạng thái chặn QC chạy khi Dev cùng vòng chưa xong (`409`), tự chuyển `waiting_po` (`gate=round_limit`) khi trượt vòng cuối hoặc lặp lỗi y hệt; phát ảnh chụp đầy đủ qua sự kiện SSE `factory` kèm `rev` đơn điệu và nhúng vào `run_snapshot` khi nối lại; tự đánh dấu `interrupted` cho bước `running` khi khởi động lại server.
  - **Vá 2 lỗi nền R1 & R3 và Ghim QC (`crew_bridge.rs`, `delegate_route.rs`, `factory/routes.rs`):** cung cấp `POST /api/threads/:id/factory/action` (`approve`/`extend`/`accept`/`abort`/`done`) giúp nút **Duyệt & chạy** hoạt động thật trên UI (R1); bảo vệ `auto_finish_if_idle` không đóng sớm phiên `mode='factory'` (R3); ưu tiên `claude` cho vai QC quyền `verify` khi CLI là `auto` để tránh lỗi giả sandbox chỉ đọc của `codex`.
  - **Industrial Factory Control Dock ngay đỉnh khung Chat (`frontend/src/factory/*`, `ChatPane.tsx`, `SubAgentCard.tsx`, `CrewStatusChip.tsx`):** đặt Dock trong luồng giữa `ThreadContextBar` và `MessageList` (`0px` khi chat thường, `40px` thanh nhịp tim khi thu gọn, mở rộng với `@container` query chống vỡ ở vùng hẹp ~640px và Mobile 390px): sơ đồ SVG 4 tầng `Plan → Dev ↔ QC → Deliver` có đường ống nét đứt chạy động nhẹ & mũi tên cong cam `↩ Trả N lỗi`, 4 ô KPI `tabular-nums`, ngăn **Soi trạm** nội tuyến tải lazy chứng cứ JSON (*"QC tự báo"*) & nút Dừng riêng, cổng duyệt *Duyệt & chạy*, 3 nút xử lý trượt vòng 3 (*Thêm 1 vòng · Nhận kèm lỗi · Bỏ*), thẻ biên nhận gọn khi xong, mặc định đóng `SubAgentCard` con thuộc dây chuyền và ẩn chip Bàn tròn trùng trên Topbar.
  - **Đồng bộ lại bộ luật khai báo (`backend/src/session/header.rs`, `AGENTS.local.md`, `shared/templates/DEV_TEAM_RULES.md`):** gỡ ép dòng chữ `🧩 Skills: none` thủ công (vì chip Live Skills đã tự hiển thị thật từ `0.46.0`) và cập nhật chuẩn vận hành Software Factory 4 tầng.

## [0.46.1] — 30/12/2026
- **Nhịp 2/3 Software Factory — Subagent Role Editor (`roles.json` 12+ vai 4 tầng), Quyền `Verify`, Tiêm prompt thật cho Worker & Gọi `@vai` trực tiếp trong chat (Kanboard `#200`, bám Stitch `screens/fb347272c0524986a14ab5760eb60d57`):**
  - **Kho vai trò `CASCADE_DATA_DIR/roles.json` & REST API (`backend/src/roles/{mod,defaults,store,resolve,routes,validate,mention,verify_guard,worker}.rs`):** quản lý 12 vai mẫu chuẩn chia theo 4 tầng Software Factory (`plan`, `dev`, `qc`, `deliver`) + vai tùy chỉnh toàn cục và ghi đè theo từng dự án; trần prompt `4096 B` UTF-8, kế thừa tự động `role_routes` cũ, dọn sạch khi xóa dự án (`workspace_crud.rs`); cung cấp `GET/PUT/DELETE /api/roles` và `POST /api/roles/reset`.
  - **Quyền `Verify` & Chống sửa tệp ngoài ý muốn (`runner/{claude,codex,agy}.rs`, `roles/verify_guard.rs`):** thực thi quyền `verify` trên 3 CLI (`claude --permission-mode auto --disallowedTools Edit,Write,NotebookEdit`, `codex --sandbox read-only`, `agy --mode plan`, chỉ siết thêm khi lượt đang ở `plan`), chụp `git status` + kích thước/mtime trước và sau khi chạy worker để phát hiện & báo cảnh báo `verify_dirty` nếu phát sinh thay đổi ngoài ý muốn.
  - **Tiêm prompt thật, ưu tiên CLI của vai & Gọi `@vai` trực tiếp (`delegate_worker.rs`, `delegate_route.rs`, `target_dispatch.rs`, `turn_start.rs`, `failover.rs`):** tiêm system prompt thật của vai và ghi `assigned` skills mặc định cho worker lẫn lượt chat gọi trực tiếp `@<vai>` (vd `@qa`, `@security`, `@ux-ui`, bỏ qua lượt remote/chỉ đọc tự động và tên tệp có `/` hoặc `.`).
  - **Giao diện Subagent Role Editor & Popup `@vai` (`frontend/src/settings/roles/*`, `api/roles.ts`, `composer/{useMentionMenu,MentionMenu}.*`, `ThreadContextBar.tsx`):** thêm tab Cài đặt **Đội hình & Vai trò** (chuyển phạm vi Toàn cục/Dự án, danh sách gom 4 tầng, chỉnh quyền `Chỉ đọc · Verify · Ghi mã`, CLI/Tier, Skill mặc định, bộ đếm byte UTF-8 `/ 4096 B`, nút Đặt lại/Xóa); nâng cấp popup `@` trong Composer hiện nhóm **Vai trò (`@vai`)** trước **Tệp & thư mục**; gỡ dropdown `Vai trò` tĩnh khỏi thanh ngữ cảnh chat và bỏ `RoleRouteEditor.tsx` cũ.

## [0.46.0] — 30/12/2026
- **Nhịp 1/3 Software Factory — Bộ đếm thời gian chạy Agent, Cảnh báo treo >10p, Dừng riêng Worker, Live Skills thật & Vá 3 lỗi nền (Kanboard `#198`, bám Stitch v2 `screens/2d5c0752d8b04710b21bc3da50d8a708` & `screens/8a92815063414e74a5ef1445d721d110`):**
  - **Bộ đếm thời gian chạy & Cảnh báo treo (`runner/{activity,workers}.rs`, `stream.rs`, `frontend/src/shared/{useClock.ts,RunTimer.tsx,observability.ts}`, `ThreadRow.tsx`, `WorkerMeter.tsx`):** theo dõi `{started_at, step, step_started_at, last_event_at, waiting_workers}` trong `RunChannel`, ghép `run_info` + `server_now` vào `/api/threads` và gửi `run_snapshot` khi nối SSE; hiển thị đồng hồ đếm sống `mm:ss`, tên bước đang chạy trên Lead, Worker và Sidebar, cảnh báo vàng khi 1 bước hoặc thời gian im lặng `>= 10 phút` (không báo giả khi Lead chờ worker còn sống); vá `delegate_forward.rs` bỏ dòng `[tool: ]` rỗng.
  - **Dừng riêng từng Worker & Chống kẹt tiến trình cháu (`runner/{process_kill,process_sink}.rs`, `delegate.rs`, `WorkerStop.tsx`):** thêm `POST /api/threads/:id/workers/:worker_id/stop` (Auth + CSRF) dừng riêng từng worker; chụp cây tiến trình con cháu qua `/proc` để diệt sạch tiến trình cháu tự `setsid` (như `chromium --headless`) và có timeout đọc stdout sau kill.
  - **Live Skills thật (`db/schema/skills.rs`, `db/skill_repo.rs`, `skills/{live,shell_reads,record}.rs`, `SkillChips.tsx`):** bắt sự kiện đọc `/SKILL.md` và công cụ `Skill` trên dòng stream gốc cả 3 CLI (trước khi cắt 120 ký tự), tra 4 nguồn (`custom`/`plugin`/`kit`/`workspace`), lưu `message_skills`, phát SSE `skill_used` và trả kèm trang `/messages`; hiển thị chip Skill trực quan (chip đặc = đã đọc thật, chip viền = được giao) trên thẻ Worker & chân tin nhắn Lead.
  - **Vá 3 lỗi nền (`cascade_delegate_mcp.py`, `delegate_wait.rs`, `crew_repo/post.rs`):** trả đủ `ok`/`cancelled`/`status` khi worker bị dừng/lỗi; đăng ký cả job đồng bộ vào sổ job trả `job_id` khi quá hạn chờ 140s thay vì timeout giả 600s; chặn `409` khi `crew_send` (`assign`/`thinking`/`handoff`) cố lách cổng duyệt PO trên phiên `proposed`.

## [0.45.0] — 29/12/2026
- **Bộ đếm Context chi tiết — Tổng quan 3 CLI cùng lúc, Phân rã MCP / Skills / Plugins / Memory & Nút dưới thanh chat (Kanboard `#196`, bám Stitch v2 `screens/f9880296737441feabfa99d229f38666` & `screens/feb55c2920d947508a9d39c52e5f4dc3`):**
  - **C0 + C1 · Chống bẩn phiên & Vá race tệp MCP tạm (`orchestrator/context_bridge/temp_file.rs`):** xác minh chạy thật `claude -p -r <id> --fork-session --no-session-persistence --output-format json "/context"` giữ `.jsonl` gốc không đổi 1 byte, 0 file fork trên đĩa, 0 LLM turn; gắn `run_id` vào tên tệp MCP tạm để lượt đo và lượt chat không xóa tệp của nhau.
  - **C2 · Ngưỡng xoay phiên `rotate_tokens` & Bỏ luật nghỉ 6 giờ (`session/rotate.rs`, `context_size/rotate_tokens.rs`, `api/settings_routes.rs`, `target_dispatch.rs`):** gỡ hẳn điều kiện nghỉ 6 giờ + 100K (`stale`) để không cắt ngang việc đang làm dở qua đêm; thêm `rotate_tokens` (`0 = tự động` hoặc `100K–1M`, kẹp trần 85% cửa sổ thật, tương thích ngược `0.44`) và route `PATCH /api/settings/context-threshold`; nạp settings cho cả `target_dispatch.rs`; giữ nguyên không truyền `--autocompact`.
  - **C3 + C4 · Context Inspector Backend (`session/inspector/{mod,attached,estimate,measure,parse,cache,detail,merge,compacted,routes}.rs`):** thêm `GET /api/threads/:id/context-detail` (trả đủ 3 CLI tức thì, 0 spawn; ước lượng phần nền agy/codex minh bạch không vượt tổng `ctx_tokens`; đọc `last_compacted_at` từ `.jsonl` của Claude) và `POST /api/threads/:id/context-detail/measure` (CSRF, single-flight, tối đa 2 lượt/máy, timeout 45s kill process group, cache 64 mục TTL 15p theo `ctx_tokens` + cấu hình, xóa cache tường minh sau `/compact`).
  - **C5 + C6 · Giao diện nút dưới thanh chat & Popup Tổng quan 3 CLI (`frontend/src/context/*`, `Composer.tsx`, `GuardLimits.tsx`):** đặt 1 nút gọn ngay thanh đáy ô nhập hiển thị `%` ngữ cảnh CLI đang dùng; bấm mở Popup ~460px (Mobile ngăn kéo đáy) hiển thị đồng thời 3 thẻ CLI (`Claude`, `agy`, `Codex`) kèm thanh phân đoạn nhiều màu, tóm tắt `MCP · Skills · Plugins · Memory`, dropdown ngưỡng tự làm mới dùng chung với Cài đặt (`GuardLimits.tsx`), nút *Dùng* / *Nén phiên* và nút *Chi tiết ⌄* bung phân rã + 5 accordion.

## [0.44.1] — 29/12/2026
- **Tự động xoay phiên CLI ngầm 0-token, Dải mốc chặng UI & Gỡ hẳn Wrap-up đẻ chat mới (Kanboard `#194`, hoàn tất C8–C9):**
  - **C8 · Tự động xoay phiên CLI ngầm & Dải mốc chặng (`session/{rotate,locks,legacy}.rs`, `history/segments/list.rs`, `failover.rs`, `target_dispatch.rs`, `frontend/src/chat/{SegmentDivider.tsx,segmentModel.ts,segment.css}`):**
    - Bật tự động xoay phiên CLI ngầm ngay trong cùng chat tại cả `failover.rs` và `target_dispatch.rs` theo ngưỡng an toàn (*Nặng:* Claude ≥ 250k / 140k cho cửa sổ 200k, Codex ≥ 60% cửa sổ thật đọc từ tệp phiên, agy ≥ 400k; *Nguội:* nghỉ ≥ 6 giờ & ≥ 100k token; *Dự phòng:* ≥ 40 lượt khi chưa đo được token); bỏ qua phiên gắn tay (`created_by_app=0`), `< 6` lượt, lượt trước lỗi/dừng, câu hỏi chờ `[CASCADE_QUESTION]`, `strict_read_only`, `team_ping`, và có công tắc khẩn `CASCADE_ROTATE=0`.
    - Không xóa phiên cũ trước khi phiên mới mở thành công (an toàn khi gặp 429); reset `ctx_hash`/`est_bytes`/`last_message_seq` khi gắn `native_id` mới; đóng chặng cũ & mở chặng mới trong `thread_segments`.
    - `GET /api/threads/:id/messages` trả thêm `segments` (tối đa 50 chặng gần nhất); giao diện hiển thị **Dải mốc phân đoạn** gọn giữa dòng chat, bấm bung thẻ tóm tắt 0-token (lý do làm mới, CLI, thời gian, chủ đề, tệp/commit & ghi chú `search_chat_history`).
  - **C9 · Gỡ hẳn Wrap-up đẻ chat mới & Giữ nút Nén Claude (`/compact`):**
    - `POST /api/threads/:id/rollover` trả `410 Gone`; gỡ bỏ `rollover.rs`, `rollover_guard.rs`, `handoff_prompt.rs`, `useWrapUp.ts`, `handoffPrompt.ts`, `rolloverThread`, banner/nút Wrap-up và CSS `.wrapup-btn`.
    - Tách riêng `frontend/src/chat/useCompact.ts` giữ nguyên nút Nén `/compact` của Claude; giữ `warn_turns`/`rollover_turns`/`auto_wrap_up` trong JSON cài đặt và liên kết `parent_thread_id` để tương thích dữ liệu & lùi phiên bản về `0.43`.

## [0.44.0] — 29/12/2026
- **Nền tảng Chat liên tục, Tải dần cuộn ngược, Cất kho (Archive) & Kho trí nhớ FTS5 0-token (Kanboard `#192`, bám Stitch `screens/a04cbf5435114fd0b14c4a233fb5ee40` & `screens/e287a03c112e4f538af7b45b3b701635`):**
  - **C1 + C2 · Sửa `seq` thật & Tải dần cuộn ngược (`api/thread_messages.rs`, `orchestrator/turn_start.rs`, `frontend/src/chat/{messagePaging,useOlderMessages,useOlderScroll,OlderButton}.*`):** `StartedTurn` trả `user_seq`/`assistant_seq` thật (vá lỗi Revert xóa nhầm tin khi chỉ tải trang cuối); `GET /api/threads/:id/messages` hỗ trợ `before_seq`, `limit`, `has_older`, `total_count` và lọc `attachments` theo trang; UI mở chat tải 40 tin gần nhất, cuộn ngược hoặc bấm *Tải tin cũ hơn* giữ nguyên vị trí cuộn, gộp trang theo `id` khi reload sau worker.
  - **C3 · Cất kho (Archive) & Gỡ Toàn Workspace (`__root__`) (`api/thread_pins.rs`, `db/thread_repo/archive.rs`, `workspace/discovery.rs`, `frontend/src/sidebar/{useArchive,ArchivedSection,archive.css}`):** thêm `PUT /api/threads/:id/archive` và `GET /api/threads?scope=archived` (chặn `409` khi đang chạy hoặc worktree `preparing`, giữ nguyên `pinned_at`, không đụng `updated_at`, tự mở lại trong `begin_turn`, bỏ qua chat cất khi giao việc/lịch); thêm nút *Cất kho* + mục thu gọn *Đã cất (N)* (kèm nhãn *Còn nhánh riêng* & nút *Mở lại*); gỡ mục *Toàn Workspace* (`__root__`) khỏi danh sách dự án (chat cũ vẫn tương thích).
  - **C4 + C5 · Chỉ mục SQLite FTS5 tiếng Việt & Chặng 0-token (`db/schema/history.rs`, `history/{normalize,index,search,backfill,segments}.rs`):** tạo `message_docs` + `message_fts` (`contentless_delete=1`, chuẩn hóa `đ/Đ → d`, tách `refs`, bọc truy vấn phrase → AND → OR, backfill nền theo lô 100 tin, kết nối đọc riêng) và `thread_segments` trích xuất metadata 0-token; Revert & xóa chat dọn sạch chỉ mục và chặng trong cùng 1 transaction.
  - **C6 · MCP tra cứu lịch sử 2 bước (`history/{routes,access,read}.rs`, `backend/scripts/cascade_history_mcp.py`):** thêm route nội bộ `/internal/history/{search,read}` và 2 tool MCP `search_chat_history` (trần 6 KB) + `read_chat_history` (trần 16 KB) + nâng cấp `get_thread_handoff` thêm mục lục chặng; cách ly cứng theo `workspace_id` tại Rust (`NULL` chỉ chính chat đó, loại `is_remote_run = 1` của chat khác, khóa hoàn toàn khi `CASCADE_RESTRICTED=1`).
  - **C7 · Cầu nối 0-token mới (`session/bridge.rs`, `orchestrator/handshake.rs`):** nâng cấp cầu nối phiên mới (trần 12 KB: yêu cầu gốc, 5 chặng gần nhất, 3 lượt gần nhất với 3.000 ký tự cuối của câu trả lời cuối, đường dẫn tệp đính kèm, `handoff_note.md`, `git status` + 3 commit, câu nhắc `search_chat_history`, bỏ câu nhắc khi remote).

## [0.43.2] — 29/12/2026
- **Vá chặn nhầm Guard OracleAgent (`backend/src/storage/protect.rs`, `backend/tests/oracle_guard.rs`):** bỏ quét từ khóa `"oracle"` trong nội dung tin nhắn người dùng, giữ nguyên bảo vệ cứng theo siêu dữ liệu & đường dẫn thật (`workspace_id`, tên/thư mục dự án, `workspace_path`, worktree, `canonicalize` chống symlink, `cwd`/`uris`/path phiên 3 CLI và tiêu đề thread) để không còn chặn nhầm khi xóa các chat `[Cascade] Lead` có nhắc tên OracleAgent trong nội dung bàn giao.

## [0.43.1] — 29/12/2026
- **Thống nhất cụm nút hạn mức CLI trên Topbar (`Topbar.tsx`, `quota.css`):** gộp 3 chip `agy`, `claude`, `codex` thành 1 cụm liền khối duy nhất (ngăn cách bằng đường kẻ dọc mảnh), hover/mở hộp *Quản lý CLI* nổi liền 1 khung thống nhất thay vì 3 nút nổi tách lẻ; bấm lại vào bất kỳ phần nào trên cụm sẽ đóng hộp.

## [0.43.0] — 29/12/2026
- **Tắt/bật MCP riêng theo từng dự án (Kanboard `#107`, bỏ OAuth) & Worktree nâng cao (Kanboard `#108`, bám Stitch `screens/45f1129700d043f3975ba05f7b50ad14`):**
  - **Vá nền Worktree & `MergeError` (`worktree/merge.rs`, `crew_merge.rs`, `workspace_routes.rs`):** tách `merge.rs`, kiểm tra `git merge --abort` thật sự thành công, phát hiện rebase dở & nhánh đã push, trả HTTP `409 merge_conflict` kèm `files`/`base_ref`/`pushed`; vá lỗi đổi thư mục dự án không ghi đè `workspace_path` của thread đang dùng worktree.
  - **MCP theo từng dự án (`mcp/{project,project_routes}.rs`, `ProjectMcpPanel.tsx`, `ProjectMcpList.tsx`):** lưu ghi đè `projects[ws_id][mcp_id]` trong `CASCADE_DATA_DIR/mcp.json` (kế thừa toàn cục + *Bật riêng / Tắt riêng*), áp dụng cho `claude` & `codex` (lọc trước `codex_usable`, dùng `entry_of`, không vượt cổng duyệt plugin/khóa bắt buộc, giữ cách ly tuyệt đối `is_remote_run`), `agy` giữ toàn cục kèm ghi chú rõ; dọn override khi xóa dự án / xóa MCP tùy chỉnh / gỡ plugin; 2 mục hệ thống `cascade_context` & `mcp-stitch` khóa không đổi.
  - **Hỗ trợ mẫu `*`/`**` trong `.worktreeinclude` (`worktree/{pattern,share}.rs`):** dùng 1 lệnh `git ls-files --others --ignored --exclude-standard --directory -z` khớp glob trong bộ nhớ (mẫu có `*` không có `/` khớp mọi cấp), trần 50 mẫu / 200 symlink, bỏ mục con khi đã nối cha, qua `is_oracle_path` và giữ nguồn trong repo.
  - **Nút “Nhờ agent rebase” khi gộp xung đột (`WorktreeChip.tsx`, `worktreeModel.ts`, `textSender.ts`):** hiện ngay cạnh danh sách tệp xung đột, ẩn với thread Teams, khóa khi đang chạy hoặc chế độ Plan; gửi `git rebase <base_ref>` (hoặc `git merge <base_ref>` nếu nhánh đã push) vào chính thread hiện tại.
  - **Tạo worktree chạy nền có tiến độ (`worktree/{state,prepare,routes}.rs`, `WorktreeProgress.tsx`, `useWorktreeState.ts`):** REST `POST /api/threads` (`worktree: true`) trả ngay ở trạng thái `preparing`, lưu sẵn đường dẫn worktree dự kiến, khóa theo repo, báo tiến độ 3 bước (*Tạo nhánh → Nối tệp → Sẵn sàng*), chặn chạy sớm tại `run_repo::begin_turn`, hỗ trợ 1 tin chờ (`202 queued` / `409` giữ bản nháp), tự dọn nếu xóa giữa chừng, chuyển `failed` không tự gửi khi khởi động lại, có nút *Thử lại / Xóa chat* và cập nhật `scripts/deploy_when_idle.py` đếm `preparing`.

## [0.42.1] — 29/12/2026
- **Đánh bóng cuối cho Teams AI & Clone Dự án (đóng Kanboard `#148`):**
  - **Nối `GET /api/rooms/local/plans` cho cả Host và Member (`frontend/src/teams/ai/{api,model,PlanActions}.tsx`, `RoomChat.tsx`):** bỏ giới hạn chỉ Member mới tải danh sách kế hoạch, hợp nhất `thread_id` & `plan_hash` từ API cục bộ qua `resolvePlanRef` để 3 nút *Xem kế hoạch*, *Duyệt & chạy tiếp*, *Bỏ* luôn hoạt động trên cả Host lẫn Member sau khi tải lại trang.
  - **Truyền `branch` khi clone Dự án cục bộ (`backend/src/api/rooms/local_clone.rs`, `rooms/clone/{job,git}.rs`):** kiểm tra tên nhánh an toàn (`git::check_branch`, chặn cờ `-…`, `..`, `@{`, ký tự điều khiển) và truyền `--branch <branch>` vào `git clone` khi người dùng/phòng chỉ định nhánh gốc (`git_base_branch`), kèm thông báo lỗi thân thiện khi nhánh không tồn tại.
  - **Dọn `team_local_agents.workspace_id` khi xóa Dự án (`backend/src/db/rooms/local.rs`):** `forget_workspace` đặt lại `workspace_id = ''` cho các agent cục bộ trỏ vào thư mục vừa xóa, bổ sung kiểm tra trong `tests/teams_foundation_041.rs`.
  - **Đóng Kanboard `#148`:** xác nhận `session::title::next_part` giữ nguyên tên gốc khi chat tiếp nối (bỏ hoàn toàn hậu tố `(phần N)` / `(Tiếp nối)`).
  - **Worker dọn phiên `0.40.0`:** giữ nguyên chế độ an toàn `dry_run = true` theo quyết định của PO.

## [0.42.0] — 29/12/2026
- **Teams AI 2 tầng — Presence thật, Away Auto-Plan chỉ đọc (Claude cho `@ping`), 6 trạng thái, Phanh cứng & Kill Switch (Kanboard `#188`, bám Stitch Project “Cascade UI”):**
  - **C1 + C2 (`4116af8`) — Tách tệp nền, Presence thật & Poller song song:**
    - Tách `runner/claude_parse.rs` và `peer_runtime/ping_launch.rs`; thêm schema `db/schema/rooms_ai.rs` (`runtime_seen_at`, `presence`, `ai_mode`, `ai_halted_at`, `hold`, `team_ai_policy`, `team_ai_ledger`) tương thích ngược 0.41.
    - `PATCH /api/rooms/:id/presence` (kiêm heartbeat), sự kiện WS `member_updated`, và nâng cấp `poller.rs` kéo song song các phòng (đóng tab trình duyệt không bị báo offline, 1 Host chết không ảnh hưởng phòng khác).
  - **C3 (`bafd900`) — Sổ cái chạy 1 lần, Phanh cứng cục bộ & Kill Switch API:**
    - `rooms/auto/{policy,ledger,decide}.rs`: mỗi `msg_id` chỉ tự chạy 1 lần (lỗi/restart không chạy lặp), bỏ qua ping cũ theo mốc từng phòng (`team_ai_marks`), phanh 20 lượt/24h gộp mọi phòng, chuỗi `(phòng, kênh, người gửi)` mốc 5/12, 2 lỗi liên tiếp tự tạm dừng (cooldown/quota không tính lỗi), tối đa 1 lượt tự động cùng lúc.
    - API cục bộ `GET/PUT /api/rooms/local/ai-policy`, `POST /api/rooms/local/ai-stop` (dừng ngay), và Host `POST/DELETE /api/rooms/:id/ai-halt` (mọi thành viên dừng 1 chạm, chỉ Host bỏ dừng).
  - **C4 (`eda7b50`) — Away Auto-Plan chỉ đọc Claude, `continue`/`discard` & Chuông:**
    - Cờ `strict_read_only` cho Claude (`--restricted --tools Read,Grep,Glob --setting-sources user --strict-mcp-config --mcp-config '{"mcpServers":{}}' --permission-mode plan`, đã kiểm chứng chạy thử thật `HOOK_RAN=NO HELLO=NO`), `auto_failover=false`, so `git status`/HEAD trước sau, giới hạn 15 phút/lượt, chặn worker dọn phiên `team_ping` khi đang chờ duyệt.
    - Kế hoạch giữ riêng trên máy chủ sở hữu (`hold="plan_ready"`, không gửi nội dung ra phòng, không chuyển `replied`), `GET /api/rooms/local/plans`, `POST /api/rooms/local/pings/:mid/{continue,discard}` (kiểm `plan_hash`/HEAD/Git, lệch trả `409`), thông báo chuông *“Kế hoạch chờ duyệt”*; sửa `tests/oracle_guard.rs` khớp cột `ignore_manifest`.
  - **C5 — Giao diện (`frontend/src/teams/ai/{AiControlBar,AiPolicyPanel,PlanActions,useAiPolicy,api,model,ai.css}`):**
    - Bám Stitch `screens/31d05ec2fefb466bb7aa7eef90a67b47` & `screens/1590f435cf514c4fb65066567936508d`: thanh điều khiển Presence + Kill Switch 1 chạm, thẻ cấu hình phanh cục bộ, popup `@` & danh sách thành viên đủ chữ trạng thái/chính sách, 6 trạng thái hiển thị & 3 nút duyệt kế hoạch trên ping (*Xem kế hoạch*, *Duyệt & chạy tiếp*, *Bỏ*).
  - **Kiểm thử:** Rust **314/314** (+ luồng Member chạy trong container có `python3` PASS + kiểm chứng Claude `--restricted` thật), Frontend **113/113** (`typecheck`, `knip`, `build`), Python **54/54**; mọi tệp ≤ 150 dòng.

## [0.41.0] — 29/12/2026
- **Clone & tạo Dự án cục bộ từ Teams Room & Gom `1 Issue = 1 Thread` an toàn (Kanboard `#187`, bám Stitch Project “Cascade UI”):**
  - **C1 + C2 (`d93a73f`) — Vá nền cô lập & Bảng `team_issue_threads`:**
    - Bỏ `link_shared` (`.env`, `AGENTS.local.md`, `.worktreeinclude`) khi `is_remote_run`; tách worktree Teams từ `origin/<git_base_branch>` thay vì `HEAD` cá nhân; dọn sạch liên kết phòng Teams (`team_local_projects`, `team_joined_rooms`, `team_rooms`) trong 1 giao dịch khi xóa Dự án.
    - Tạo bảng `team_issue_threads` (khóa 6 trường `(host_url, room_id, issue_id, workspace_id, agent_id, is_remote_run)` + unique `is_current=1`), thêm `done_at` trong `work::update`, chuyển `is_current` sang thread con khi rollover.
  - **C3 + C4 (`5bcd5d2`) — Gom `1 Issue = 1 Thread` trên 4 đường & Vòng đời `done_at`:**
    - Luồng chung `rooms/issue_thread.rs` nối cả 4 đường (Host dispatch, Host tự nhận, Member duyệt, Member tự nhận): ghi lại `execution_mode`/CLI/tier/role/skills trước mỗi lượt (chống giữ quyền cũ), kiểm bận trả `409` trước khi claim Host, thêm `GET /api/rooms/local/issue-threads`.
    - Hạn dọn `team_issue` = `max(done_at, last_used_at) + 7 ngày` (chưa Done không dọn; mở lại hủy dọn; rời/xóa phòng đánh dấu Done; backend Member định kỳ đồng bộ `done_at` bằng giờ máy mình qua `issue_sync.rs`).
  - **C5 (`727ed65`) — Backend Clone an toàn & API liên kết (`rooms/clone/{mod,git,job}.rs`, `api/rooms/local_clone.rs`, `storage/linked_ws.rs`):**
    - `POST/GET/DELETE /api/rooms/local/clone`, `PUT /api/rooms/local/workspace` (không đổi `joined.id` / `last_seen_seq`): chỉ nhận `https://` (chặn IP nội bộ/`100.64/10`/userinfo, ghim IP), hỗ trợ repo private HTTPS bật tay (`use_login`), chặn tên `shared`/`cascade`/`sandbox`/`__root__`/`*oracle*`, trả `409 existing_repo` khi thư mục cùng `origin` cho phép liên kết có sẵn, `linked_workspaces.ignore_manifest` chống repo clone tự nhận `project.yaml`/Kanboard, phát hiện tệp cấu hình agent trả `default_plan: true`.
  - **C6 — Giao diện (`frontend/src/teams/{CloneProject,RoomWorkspaceField,useClone,cloneApi,cloneModel,issues/IssueThreads}.tsx`):**
    - Bám Stitch `screens/11a8f24a42004f3489e1c2c190a47a1d` & `screens/e98056527b1949c39c6fac5af9f8d0fe`: `CloneProject` dùng chung ở Git mặc định phòng, Project phụ & bước 2 `JoinRoomModal` (có nút *Mở Dự án →* tải lại Sidebar & đặt Plan khi `default_plan`), `IssueThreads` hiển thị *Phiên trên máy này* phân tách Tin cậy / Hạn chế cho cả Host & Member.
  - **Kiểm thử:** Rust (`lib` **91/91**, `teams_foundation_041` **2/2**, `teams_issue_threads` **3/3**, `teams_clone` **4/4** + `rooms_*`), Frontend **107/107** (`typecheck`, `knip`, `build`), Python **54/54**; mọi tệp ≤ 150 dòng.

## [0.40.0] — 28/12/2026
- **Vòng đời phiên ẩn 3 CLI (Mô hình C), đồng bộ Ghim DB, ẩn phiên Teams khỏi Sidebar cá nhân & Guard OracleAgent cứng (4 commit, bám Stitch Project “Cascade UI”):**
  - **Commit 1 (`c1254b4`) — Guard OracleAgent cứng (`storage/{protect,delete,native_cleanup,inventory,agy,scan,mod}.rs`, `api/thread_actions.rs`, `api/workspace/workspace_crud.rs`, `worktree/{api,ops}.rs`):**
    - Thêm `cwd` & `uris` vào `Conversation`; tạo `protect.rs` kiểm tra workspace, đường dẫn đã canonicalize (chống symlink), tiêu đề, project và tin người dùng (không quét `AGENTS.local.md`) trên mọi đường xóa (phiên, thread, project, worktree) — trả `409 protected_oracle` **trước giao dịch DB**.
    - Sửa `native_cleanup.rs` không xóa sổ khi kiểm kê lỗi.
  - **Commit 2 (`be0c20d`) — DB & API (`db/schema/lifecycle.rs`, `db/lifecycle_repo.rs`, `db/thread_repo/{list,pins,message}.rs`, `api/thread_pins.rs`, `storage/lifecycle.rs`):**
    - Thêm cột `kind` (`personal | schedule | team_ping | team_issue`), `archived_at`, `pinned_at`, `pin_changed_at` trên `threads` + migration 1 lần; tạo bảng mới `native_session_lifecycle` (không có dòng = đóng băng phiên cũ, tương thích lùi về `0.39`).
    - API mới: `GET /api/threads?scope=personal|team|all` (mặc định `personal`, luôn trả kèm mọi chat ghim `pinned[]`), `PUT /api/threads/:id/pin` (không đổi `updated_at`), `POST /api/threads/pins/import`, `GET /api/storage/lifecycle`.
  - **Commit 3 (`c43f374`) — Giao diện (`frontend/src/sidebar/{threadList,useThreadList}.ts`, `frontend/src/storage/{LifecycleSection.tsx,lifecycleModel.ts,lifecycle.css}`, `shared/oracle.ts`):**
    - Giữ Sidebar tối giản đúng như cũ (ẩn `team_ping`/`team_issue`, đồng bộ Ghim DB + tự import 1 lần từ `localStorage`); gắn mục **Vòng đời phiên ẩn 3 CLI (Dry-run)** vào trang Quản lý dung lượng hiện có (badge Dry-run, 3 ô số, bảng/thẻ Responsive hiển thị 🛡️ Bảo vệ OracleAgent, ❄️ Đóng băng, 🧹 Dự kiến dọn); hiện lỗi tiếng Việt rõ khi dính `protected_oracle`.
  - **Commit 4 — Worker dọn phiên Dry-run (`storage/{lifecycle_worker,lifecycle_claim}.rs`):**
    - Chạy nền sau 120s, lặp 30 phút (`MissedTickBehavior::Skip`), tối đa 20 mục/vòng, giữ khóa `rollovers.acquire(thread)`, kiểm lại active/ghim/TTL/guard Oracle; **mặc định chạy ở chế độ `dry_run = true`** (chỉ ghi log, chỉ xóa thật khi đặt `CASCADE_LIFECYCLE_DELETE=1`).
  - **Kiểm thử:** Rust (`lib` **91/91**, `oracle_guard` **2/2**, `lifecycle_api` **3/3**, `lifecycle_worker` **2/2**), Frontend (**105/105**, `typecheck`, `knip`, `build`), Python (**54/54**); mọi tệp ≤ 150 dòng.

## [0.39.2] — 28/12/2026
- **Vá nóng bảo mật lượt remote (Teams): chặn cứng `agy`, bật `CASCADE_RESTRICTED=1` & cô lập 100% MCP cá nhân trên `claude`/`codex`:**
  - **Chặn `agy` lượt remote (`orchestrator/{remote_gate,turn_start}.rs`, `runner/mod.rs`, `api/integrations/{target_dispatch,delegate_worker}.rs`):** loại `agy` khỏi danh sách ứng viên khi `cli=auto` (mặc định giao việc remote sang `claude`), trả `409 Conflict` nếu yêu cầu thẳng `agy`, và chặn lớp cuối tại `build_command`. (Chat cá nhân, dự án cá nhân & Lên kế hoạch nội bộ vẫn dùng `agy` bình thường.)
  - **Khóa `cascade_context_mcp.py` (`CASCADE_RESTRICTED=1`):** lượt remote gắn biến `CASCADE_RESTRICTED=1`; `cascade_context_mcp.py` trả `tools: []` và từ chối mọi `tools/call`.
  - **Cô lập MCP cá nhân (`runner/claude.rs`, `runner/codex.rs`):** truyền `--mcp-config '{"mcpServers":{}}' --strict-mcp-config` cho `claude` (đã chạy thử thật: nạp 0 MCP) và `--ignore-user-config --disable apps --disable plugins` cho `codex` (vì `-c mcp_servers={}` không tắt được MCP trong `config.toml`; đăng nhập vẫn giữ nguyên).
  - **Kiểm thử:** Rust **287/287**, Python **54/54** (`test_remote_restricted_mcp.py`); mọi tệp ≤ 150 dòng.

## [0.39.1] — 28/12/2026
- **Trung lập hóa hướng dẫn cứu hộ mật khẩu `RESET_AUTH` & thêm CSP sandbox cho SVG trên `/api/files/raw`:**
  - **Frontend (`frontend/src/auth/text.ts`):** gỡ đường dẫn ghi cứng CasaOS (`/DATA/AppData/cascade/`) khỏi màn hình Khôi phục truy cập; đổi sang hướng dẫn trung lập áp dụng cho mọi môi trường cài đặt (`CASCADE_DATA_DIR`, mặc định `~/.cascade` khi cài trực tiếp hoặc thư mục volume gắn vào `/data` trên Docker/NAS) mà không tiết lộ đường dẫn máy chủ trước khi đăng nhập.
  - **Backend (`backend/src/api/integrations/files.rs`, `backend/tests/files_raw.rs`):** gắn `Content-Security-Policy: sandbox; default-src 'none'; style-src 'unsafe-inline'` (không `allow-scripts`) và `X-Content-Type-Options: nosniff` khi phục vụ tệp `image/svg+xml` qua `/api/files/raw`.
  - **Kiểm thử:** Rust `files_raw` **3/3**, Frontend **98/98** (`typecheck`, `knip`, `build`), Python **53/53**; mọi tệp ≤ 86 dòng.

## [0.39.0] — 28/12/2026
- **Plugin ngoài từ URL GitHub — Ghim SHA, chép Skill an toàn & Duyệt MCP theo Hash (4 commit, bám Stitch Project “Cascade UI”):**
  - **Commit 1 (`b2cac67`) — Nền móng Skill & MCP (`skills/{effective,mirror,active,store,mod}.rs`, `mcp/{probe,probe_run,agy_guard,agy_sync,attach,custom_check}.rs`):**
    - Gộp `effective_skills(cfg)` dùng chung cho `sync`, `has_enabled`, `resolve`, `selectable`, `/slug`; nâng cấp chép cả thư mục skill (kèm `references/`, `scripts/`, bỏ mục ẩn, symlink, `CLAUDE.md`/`AGENTS.md`/`GEMINI.md`).
    - Tách `probe.rs` → `probe_run.rs`; sửa `agy_guard` nhận `enabled`/`clis` hiệu lực; đối chiếu `agy mcp list` sau khi gỡ; tách `static_env` (bảng `-c mcp_servers.<id>.env`) khỏi `cmd.envs` của tiến trình Codex và mở rộng `PROTECTED` (`BASH_ENV`, `NODE_OPTIONS`, `OPENAI_BASE_URL`, `HTTPS_PROXY`, `NO_PROXY`… — lưu ý: Custom MCP trên Codex đặt các biến này sẽ không nhận được nữa và có cảnh báo); cấm tiền tố `plg-` trong `custom_check.rs`.
  - **Commit 2 (`9c89ba2`) — Clone cô lập, Manifest & Skill Plugin (`backend/src/plugins/{mod,repo_url,clone,tree,manifest,manifest_mcp,staging,store,install,skills,routes}.rs`, `kit/library.rs`):**
    - Chỉ nhận `https://github.com/<owner>/<repo>`; clone độc lập (`env_clear`, `HOME` tạm rỗng, `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_ALLOW_PROTOCOL=https`, `http.followRedirects=false`, `core.symlinks=false`, `--no-checkout` + `ls-tree` chặn submodule/giới hạn dung lượng/bỏ qua & đếm symlink, xóa `.git`).
    - Xem trước clone vào `.staging/<nonce>/` (hết hạn 30p) → cài đặt lưu theo `plugins/<id>/<sha>/`, đổi con trỏ nguyên tử `plugins.json` (`0600`); chỉ nhận plugin ở gốc repo; bỏ qua và liệt kê `hooks/`, `rules/`, `commands/`, `agents/`, `bin/`, `.lsp.json` (nhãn *Dùng được một phần*); nối skill plugin vào `effective_skills` & Nguồn kiến thức (`source: "plugin"`).
  - **Commit 3 (`3972eb5`) — MCP Plugin (`plugins/{mcp,mcp_def,mcp_vars,mcp_build,mcp_api}.rs`, `mcp/attach_headers.rs`, `mcp/view.rs`):**
    - Duyệt theo `approved_hash` (gắn commit SHA khi dùng `${CLAUDE_PLUGIN_ROOT}` hoặc đường dẫn tương đối), so lại hash mỗi lần dựng `active()` và trước khi chạy thử (`409` nếu lệch/chưa duyệt); tự tắt MCP khi cập nhật đổi hash; chỉ mở cho `claude` và `codex` (chưa mở `agy` ở `0.39.0`); biến `${VAR}` trong env/header thành ô người dùng nhập mã hóa bằng `env_enc`; cách ly 100% lượt remote.
  - **Commit 4 — Giao diện & Nguồn kiến thức (`frontend/src/plugins/*`, `McpTab.tsx`, `PluginMcpList.tsx`, `SettingsPanel.tsx`, `kit/{KitLibrary,KitReader,KitPage}.tsx`):**
    - Bám Stitch `screens/4e83e0346820483a9590fd57e1531c4d` (Desktop) & `screens/6ab2e0b84c9e405693157c32eafd7913` (Mobile 390px): khu vực **Plugin ngoài (GitHub)** trong tab **Skills & Plugin**, `PluginCard`, Modal cài 2 bước, Hộp duyệt MCP riêng (không dùng `window.confirm`), Modal cập nhật hiển thị diff, mục chỉ đọc kèm *"Mở plugin"* trên tab MCP, và nguồn thứ ba `"Plugin"` trong Nguồn kiến thức.
  - **Kiểm thử:** Rust **283/283**, Frontend **98/98** (`typecheck`, `knip`, `build`), Python **53/53**; mọi tệp ≤ 150 dòng.

## [0.38.0] — 28/12/2026
- **Nhập nhanh JSON `mcpServers` (2 bước, mặc định tắt), mã hóa `env` trong `mcp.json`, nâng cấp `env_vars` Codex & Huy hiệu tương thích CLI (bám Stitch Project “Cascade UI”):**
  - **Backend — Commit 1 (`api/mod.rs`, `lib.rs`, `mcp/{env_enc,custom,custom_check,toggle,attach,probe,routes,mod}.rs`):**
    - Tách route MCP sang `mcp::routes::routes()` và tách `custom.rs` giữ mọi tệp ≤ 150 dòng; bổ sung `upsert_in(&mut Stored, …)` tránh deadlock `std::Mutex`.
    - Mã hóa toàn bộ `env` không rỗng trong `mcp.json` bằng `cfg.master_key` với tiền tố `enc:v1:` (giữ nguyên `""` không mã hóa); tự chuyển đổi một lần lúc khởi động trong `store::modify`; giải mã tập trung tại `Custom::resolve` (lỗi giải mã → không gắn server + cảnh báo); đổi tên biến giữ `•••` trả 400.
    - Nâng cấp Codex (`attach.rs`): chuyển `env` sang `cmd.env` + `env_vars` (chặn ghi đè biến nhạy cảm `PATH`, `HOME`, `OPENAI_API_KEY`, `CODEX_HOME`, `CASCADE_*`… và xử lý trùng biến khác giá trị); đặt `startup_timeout_sec=60` cho cả `stdio` lẫn `http`.
  - **Backend — Commit 2 (`mcp/{import,import_parse,token_scan,compat,probe_cache,agy_guard,view}.rs`):**
    - `POST /api/mcp/import/preview` & `/apply` (giới hạn 256 KB / 50 server, nhận cả `mcpServers` & `servers`, `streamable-http` → `http`, bỏ qua `sse`/`${VAR}`/`cwd`/`envFile`/≥2 header, trùng preset cho phép đổi mã ở bước 2, `apply` nguyên tử 1 lô, mặc định `enabled: false`, không gọi `agy_sync`).
    - Quét token trần trong `args`/`url` ở ranh giới từ ≥ 16 ký tự + cặp `--api-key`/`--token` tách rời + `user:pass@`/`?key=` (không báo nhầm `task-master-ai`, `${VAR}`, `YOUR_`).
    - Huy hiệu tương thích tĩnh (`compat`: token trần, trùng `secret_env` Codex kể cả khi tắt, lỗi giải mã) tách bạch với kết quả chạy thử (`last_probe` lưu in-memory theo `id + hash cấu hình`, không lưu chuỗi lỗi, cảnh báo `slow_codex > 60s`).
    - Bảo vệ MCP ngoài trên `agy` (`agy_guard.rs`): trả `409 Conflict` (`external_agy_conflict:`) khi bật/lưu MCP trùng tên MCP ngoài của `agy` trừ khi xác nhận `force: true`.
  - **Frontend (`frontend/src/mcp/{McpImportModal,ImportPreview,McpCompatBadges,importModel,compatModel,probeState,McpTab,McpCard,CustomMcpCard,parts,api,text,mcp-import.css,mcp-cards.css}`):**
    - Bám Stitch `screens/5c3bcd6279d34d3487c4448952d77463` (Desktop) & `screens/78ca9a541dd7433f82f7cea48953effb` (Mobile 390px): Modal 2 bước nhập JSON (xóa state khi đóng, không lưu `localStorage`), 2 pill tương thích tách bạch (giờ VN), nhãn *“Env đã mã hóa”* chỉ hiện khi có env, chip CLI giữ trạng thái chọn, hộp xác nhận khi trùng MCP ngoài `agy`, Mobile 390px nút chạm ≥ 40px.
  - **Kiểm thử:** Rust **270/270**, Frontend **92/92** (`typecheck`, `knip`, `build`), Python **53/53**; mọi tệp ≤ 150 dòng.

## [0.37.1] — 28/12/2026
- **Vá dứt điểm hiển thị ảnh Stitch trong HTML & cập nhật tab Design (kèm Project Stitch mới `"Cascade UI"`):**
  - **Backend (`api/integrations/stitch/{proxy,image,project,mod,screens,order,local}.rs`, `workspace/raw_image.rs`, `api/integrations/files.rs`):**
    - Hỗ trợ đầy đủ định dạng ảnh JSON mới (`dataString` + `imageMetadata.mimeType`) ở cả `/api/stitch/file` (`download_file`) và `/api/stitch/asset` (`:download`), mục text không có ảnh bỏ qua an toàn, nới `valid_file_name` sang `[A-Za-z0-9_-]`, chỉ nhận MIME ảnh an toàn (PNG/JPEG/WebP/GIF) với trần đọc raw 11,5 MB / giải mã 8 MB.
    - Thêm `screen_order` trong `stitch.json` (ghi nguyên tử temp + rename), chèn màn mới lên đầu danh sách thay vì nối xuống cuối sau màn cũ, lọc mã chat theo `project_id`, không xóa mã đã lưu khi lỗi tạm thời và kiểm tra lại `project_id` trước khi ghi; vẫn chạy `discover` khi `list_screens` lỗi; xếp màn cục bộ theo `mtime` giảm dần trước khi cắt 32.
    - Cho phép `/api/files/raw` phục vụ tệp HTML tối đa 4 MB kèm `X-Content-Type-Options: nosniff` và `Content-Security-Policy: sandbox allow-scripts…` để nút **Mở gốc ↗** trong `FilePane` hoạt động an toàn.
  - **Frontend (`overview/htmlBridge.ts`, `overview/OverviewHost.tsx`, `overview/design/DesignPane.tsx`, `overview/overview.css`):**
    - Bỏ `ASSET_CACHE` trong RAM của `htmlBridge.ts` và nạp ảnh nội bộ với `cache: "no-cache"` để ảnh sửa mới hiện ngay mà không cần F5 cứng.
    - Truyền `running` vào `DesignPane` để tự tải lại danh sách màn Stitch ngay khi lượt agent kết thúc; thêm trạng thái đang tải; đưa màn Stitch lên trước màn cục bộ; rút gọn ID hiển thị (8 ký tự cuối + `.design-id` cắt ellipsis, `min-width: 0`) nhưng giữ đủ 32 ký tự hex trong `title` và nút **Đưa vào chat**.
  - **Kiểm thử:** Rust **255/255**, Frontend **86/86** (`typecheck`, `knip`, `build`), Python **53/53**; mọi tệp ≤ 150 dòng.

## [0.37.0] — 28/12/2026
- **Custom Skill, kích hoạt `/slug` + `INDEX.md`, kiểm tra tương thích tĩnh 3 CLI & Tab Cài đặt → Skills & Plugin (bám Stitch Design System `Cascade`):**
  - **Backend (`skills/{mod,store,fetch,fetch_http.py,check,active,routes}.rs`, `workspace/{catalog,slash}/*`, `runner/{mod,agy,claude}.rs`, `session/header.rs`, `orchestrator/handshake.rs`, `kit/library.rs`):**
    - Kho riêng tại `CASCADE_DATA_DIR/skills/<slug>/SKILL.md` + `skills.json` (mutex + ghi nguyên tử `0600`); kiểm slug `^[a-z0-9][a-z0-9-]{1,31}$` (từ chối trùng hệ thống/builtin/route); sửa `validate_skills` khi catalog rỗng.
    - Nhập từ URL GitHub (`POST /api/skills/fetch`): chỉ nhận `github.com` / `raw.githubusercontent.com`, kiểm host từng redirect, giới hạn 256 KB, xem trước trước khi lưu.
    - Kiểm tra tương thích tĩnh (`check.rs`): kiểm YAML frontmatter `name`/`description`, cảnh báo phần riêng Claude (`allowed-tools`, `$ARGUMENTS`, `context: fork`).
    - Kích hoạt thật cho 3 CLI (`active.rs`): dựng `active-skills/<cli>/` (`INDEX.md` + bản sao skill đang bật), mở `discover_slash_items` trả skill đang bật cho `/slug`, thêm 1 dòng header trỏ `INDEX.md` (có công tắc bật/tắt), tách `skill_dirs` khỏi `context_dirs` (Codex Edit không ghi vào kho), và **cách ly hoàn toàn lượt remote (`is_remote_run`)**.
    - Mở rộng `GET /api/kit/library` gắn nhãn `source: "system" | "custom"` và đọc custom skill an toàn theo slug (`GET /api/skills/:slug`).
  - **Frontend (`frontend/src/skills/*`, `SettingsPanel.tsx`, `KitLibrary.tsx`, `KitPage.tsx`, `KitReader.tsx`):**
    - Tab **Skills & Plugin** ngay cạnh **MCP** trong Cài đặt AI (bám màn hình Stitch `screens/076b373870b74f5f895f7c1db5dd279f`), ẩn nút Lưu chung ở 2 tab lưu ngay (`mcp`, `skills`), trình soạn `SKILL.md` toàn màn hình trên mobile, modal Nhập từ GitHub 2 bước, công tắc 3 CLI và badge tương thích tĩnh.
    - Trang **Nguồn kiến thức** hiển thị chung skill *Hệ thống* & *Tùy chỉnh* và đọc trực tiếp qua API theo slug.
  - **Kiểm thử:** Rust **248/248** + 86 targeted tests (`skills_flow`, `kit_library`, `mcp_remote`, `--lib`), Python **53/53** (`test_skill_fetch.py`), Frontend **85/85** (`typecheck`, `knip`, `build`); mọi tệp ≤ 150 dòng.

## [0.36.4] — 28/12/2026
- **Đồng bộ `mcp-stitch` cho `agy` (`mcp/agy_sync.rs`, `api/integrations/stitch/mod.rs`, `orchestrator/context_bridge.rs`):** trước đây `context_bridge.rs` chỉ gắn `mcp-stitch` cho `claude` và `codex`, bỏ quên `agy`; đồng thời lưu Stitch API key ở tab Kết nối không gọi `agy_sync::sync`. Nay `agy_sync::sync` tự thêm/gỡ `mcp-stitch` theo khóa Stitch hiện có (chạy khi lưu khóa và trong `AGY_MCP_INIT`) để cả 3 CLI đều thiết kế trực tiếp vào Stitch.

## [0.36.3] — 28/12/2026
- **Tách “Lịch chạy” → “Lên kế hoạch” thành công cụ nội bộ thuần túy, gỡ Teams Room & dời khỏi Cài đặt:**
  - **Backend (`scheduler/{models,repo,service,worker}.rs`, `api/integrations/schedules.rs`):** xóa `scheduler/room_run.rs` và nhánh kiểm tra/chạy phòng nhóm; API không còn nhận/trả `room_id`, `agent_id` (bỏ qua an toàn nếu client cũ gửi thừa); **giữ nguyên 2 cột DB cũ** (không DROP); lúc khởi động server tự tạm tắt (`enabled = 0, next_run_at = NULL`) mọi lịch cũ còn gắn `room_id` kèm cảnh báo log.
  - **Frontend (`AppRail.tsx`, `rail.css`, `AdminView.tsx`, `OverviewDrawer.tsx`, `OverviewHost.tsx`, `SchedulesPane.tsx`, `SchedulesPage.tsx`, `ScheduleForm.tsx`):** xóa `ScheduleRoomFields.tsx`; đổi **“Lịch chạy” → “Lên kế hoạch”** và **“Agent” → “AI trong chat”**; gỡ khỏi **Cài đặt**; thêm mục thứ 5 **Lên kế hoạch** lên **AppRail** (5 nút đều nhau trên mobile) và thêm hàng **Lên kế hoạch** trong side tab **Tổng quan** (bản gọn theo Workspace, tạo nhanh, chạy ngay, mở thread gần nhất, mở rộng).
  - **Kiểm thử:** Rust `schedule_flow` (4/4), `rooms_phase3` (3/3), `--lib` (79/79); Python `test_schedule_mcp.py` (5/5); Frontend **83/83** (`typecheck`, `knip`, `build`); mọi tệp ≤ 150 dòng.

## [0.36.2] — 28/12/2026
- **Hotfix UX: bấm Áp dụng / Áp dụng tất cả trong `StaleModelsCard` tự lưu ngay (`StaleModelsCard.tsx`, `TierMapEditor.tsx`, `SettingsPanel.tsx`):** trước đây nút Áp dụng chỉ cập nhật bản nháp tạm nên dễ quên bấm `Lưu` khiến cảnh báo model cũ lặp lại. Nay bấm Áp dụng tự gọi `saveOrchestratorSettings`, cập nhật `draft` + `settings` và báo *“Đã áp dụng & lưu.”* ngay tại thẻ (nếu lỗi mạng sẽ giữ nháp và nhắc bấm Lưu).

## [0.36.1] — 28/12/2026
- **Vá 6 lỗi nền MCP & cách ly lượt remote (`mcp/store.rs`, `agy_sync.rs`, `probe.rs`, `probe_http.py`, `attach.rs`, `context_bridge.rs`, `handshake.rs`):**
  - **Kho `mcp.json` nguyên tử & mutex chung (`mcp/store.rs`, `mcp/agy_sync.rs`):** dùng khóa chung cho mọi thao tác đọc-sửa-ghi `mcp.json`; khi JSON hỏng thì báo lỗi và giữ nguyên tệp (không coi là rỗng rồi ghi đè); ghi tệp tạm quyền `0600` + `sync_all()` + `rename`; `agy_sync::sync` đọc lại tệp sau khi gọi `agy` và chỉ cập nhật `agy_synced`.
  - **Siết `probe` (`mcp/probe.rs`, `mcp/probe_http.py`):** tắt HTTP redirect để không rò header/khóa sang host khác; `stdio` dùng `env_clear()` + whitelist env tối thiểu và chạy trong process group riêng (kill cả nhóm khi hết giờ); tách `probe::run(&Active)` dùng lại cho 0.38/0.39.
  - **Chặn trùng `secret_env` trên Codex (`mcp/attach.rs`, `mcp/routes.rs`):** bỏ qua/cảnh báo khi 2 MCP stdio trùng biến env khóa thay vì ghi đè nhau trên `codex`.
  - **Cách ly lượt `is_remote_run` (`context_bridge.rs`, `handshake.rs`, `session/header.rs`):** chặn slash skill gợi ý cục bộ, tên skill thread và đường dẫn `context.md`/`checkpoint.md` cho lượt remote; cảnh báo log khi `agy` có thể thấy MCP toàn cục.
  - **Kiểm thử:** bổ sung `mcp_store.rs`, `mcp_probe.rs`, `mcp_remote.rs`, `test_mcp_probe_http.py` — **245/245** Rust tests (`./scripts/cargo_check.sh`) và **51/51** Python tests đạt.

## [0.36.0] — 28/12/2026
- **Nguồn kiến thức tự động cập nhật ngầm 6 giờ & ẩn toàn bộ UI Git:**
  - **Backend (`kit/state.rs`, `kit/auto.rs`, `kit/actions.rs`, `api/integrations/kit_routes.rs`):** lưu trạng thái nguyên tử tại `CASCADE_DATA_DIR/kit_update.json`; vòng lặp nền kiểm tra sau khởi động 60s + mỗi 6 giờ (`MissedTickBehavior::Skip`), chỉ `merge --ff-only` (`--no-overwrite-ignore`) và đồng bộ dự án khi hệ thống rảnh và gốc repo là kit (hoặc có tệp đánh dấu `.cascade-kit`); xung đột/rẽ nhánh giữ nguyên và lưu cảnh báo bền vững.
  - **API không lộ Git:** `GET /api/kit/status` chỉ đọc trạng thái đã lưu (không branch/SHA/remote/commit), thêm `POST /api/kit/auto {enabled}`, `POST /api/kit/update` dùng `try_lock`, gỡ route `POST /api/kit/commit`; `POST /api/kit/projects/sync` thành công tự xóa `sync_error`.
  - **Frontend (`KitUpdateBar.tsx`, `KitPage.tsx`, `KitSync.tsx`, `api.ts`, `text.ts`, `kit.css`):** bỏ toàn bộ UI Git (badge branch/head, remote, commit/push) và xóa `ChangeList.tsx` mồ côi; hiển thị gọn trạng thái cập nhật giờ VN, công tắc **Tự động cập nhật (mỗi 6 giờ)**, nút **Kiểm tra ngay** và `ProjectSync`; vùng chạm mobile ≥40px.
  - **Kiểm thử:** viết lại `kit_source.rs`, thêm `kit_state.rs` và `frontend/tests/kitStatus.test.mjs` (**83/83** Frontend tests, `typecheck`, `knip`, `build` đạt).

## [0.35.0] — 28/12/2026
- **Chọn đúng Người vs AI (`@<máy>` vs `@<máy> (AI)`), nhãn 3 mức & Nút Chuông thông báo gom chung:**
  - **Backend (`db/schema/rooms_notifications.rs`, `db/rooms/notifications*.rs`, `api/rooms/notifications.rs`, `chat_poll.rs`, `posts.rs`, `failover.rs`, `peer_queue.rs`):** bảng `notifications` (giữ 500 mục, `dedupe_key`, `read_at`, dọn khi xóa thread/rời phòng); API `GET /api/notifications` (trả `unread` chính xác) & `POST /api/notifications/read` (`ids` | `up_to_id` | `thread_id` | `host_url+room_id+channel_id`, chỉ đánh dấu `issue_id = ''` khi mở kênh); thêm `target_kind` (`"human" | "ai"`), `kind: "ai"` trên tin AI, `reply_to_member_id` (máy chủ tự suy chống giả mạo), `notify_from_seq` (chống bão tin cũ khi vào/vào lại phòng); ghi `run_done`/`run_failed` trực tiếp ở `failover.rs` (bỏ qua `cancelled`).
  - **Frontend (`NotificationBell.tsx`, `useNotifications.ts`, `useRoomNav.ts`, `lazyViews.ts`, `pingModel.ts`, `usePing.ts`, `PingBar.tsx`, `MessageItem.tsx`):** popup `@` tách rõ **`@<máy>` · Nhắn người** (Enter mặc định) và **`@<máy> (AI)` · Giao AI làm**; nhãn 3 mức chính xác phân biệt người rep (*Đã trả lời*) vs AI rep (*AI của \<máy\> đã trả lời*); nút chuông gắn ở **cả Topbar lẫn header TeamsView** (+ chấm số trên `AppRail`), gộp tin thường theo kênh, *"Đọc hết"* dùng `up_to_id`, Browser Notification trên desktop HTTPS khi ẩn tab; bấm mục nhảy thẳng đúng thread / phòng / kênh.
  - **Kiểm thử:** `cargo test` toàn bộ backend (0 cảnh báo) + **31/31** `rooms_*` tests chạy thật với `python3`; Frontend **81/81** (`typecheck`, `knip`, `build`), Chromium Desktop & Mobile và `ui_gate.py` đều đạt.

## [0.34.0] — 28/12/2026
- **Nhiều kênh chat chuyên biệt trong 1 Room (`team_channels`):**
  - **Backend (`db/rooms/channels.rs`, `api/rooms/channels.rs`, `rooms_chat.rs`, `posts.rs`, `snapshot.rs`, `messages.rs`):** tận dụng `team_channels` sẵn có (chỉ thêm `description`, `archived_at`, và `team_issues.channel_id` — không đổi `content_hash_v2`, không có `DELETE` kênh); `POST /channels` & `PATCH /channels/:cid` chỉ Host (lưu trữ kênh mặc định trả `409`); gỡ gộp kênh ở `messages.rs`, `posts.rs`, `snapshot.rs` (lấy `500` tin phòng + `100` tin/kênh tránh kênh ồn che kênh vắng); hàm chung `channels::resolve` rơi mềm về kênh mặc định; `features: ["attachments", "channels"]`; `@ping` và `self_claim` báo kết quả về đúng kênh gốc.
  - **Lưu ý dữ liệu cũ:** tin cũ ở kênh phụ từ thời `0.28` sẽ hiện lại đúng kênh đó.
  - **Frontend (`ChannelBar.tsx`, `ChannelPane.tsx`, `ChannelModal.tsx`, `channelModel.ts`, `teamsChannels.css`, `RoomChat.tsx`, `IssueComments.tsx`):** dải chip chọn kênh gọn ngay đầu tab Chat (giữ 2 cột, badge `@ping` từng kênh kể cả kênh lưu trữ còn ping); `ChannelPane` lazy-mount + ẩn bằng `hidden` giữ riêng nháp/ảnh/ping từng kênh; trích dẫn tra trên toàn bộ `snap.messages`; `/viec` gửi kèm `channel_id` kênh đang mở; ẩn dải kênh nếu Host thiếu `features: ["channels"]`.
  - **Kiểm thử:** `rooms_*` (**28/28**, gồm `rooms_channels`), `--lib` (**79/79**), chạy thật đủ 5 bộ Peer test trong `python:3.11-slim-bookworm`; Frontend **76/76** (`typecheck`, `knip`, `build`), Chromium Desktop & Mobile và `ui_gate.py` đều đạt.

## [0.33.0] — 28/12/2026
- **Nâng cấp ô soạn “Chat chung” — tối giản, Đính kèm ảnh federated & lệnh `/viec`:**
  - **Backend đính kèm ảnh an toàn (`db/schema/rooms_attachments.rs`, `db/rooms/attachments.rs`, `api/rooms/attachments.rs`, `posts.rs`, `host.rs`, `snapshot.rs`):** bảng `team_attachments`, lưu tệp tại `CASCADE_DATA_DIR/room_attachments/<room_id>/<key>`, kiểm magic bytes **PNG / JPEG / WebP** (từ chối SVG/GIF, `5 MB/ảnh`, `200 MB/phòng`, dọn mồ côi `>24h`), header `nosniff` + `CSP: default-src 'none'; sandbox`; điền `attachments` ở cả `recent`, `after_seq`, và `messages::get` (không mất ảnh khi đổi trạng thái ping); `snapshot` thêm `features: ["attachments"]`; xóa phòng dọn luôn thư mục ảnh; prompt ping báo rõ nếu tin có N ảnh đính kèm.
  - **Frontend ô soạn gọn + ảnh + `/viec` (`api/roomAttachments.ts`, `chatCommand.ts`, `useRoomImages.ts`, `ComposerMenu.tsx`, `CommandMenu.tsx`, `ComposerChips.tsx`, `RoomImage.tsx`, `teamsCompose.css`):** bỏ 2 ô gõ tay `Nhánh Git`/`Link báo cáo`, nút `⎇` và dòng `@ Ping máy` cố định → 1 hàng gọn **`[+] [@] [ô nhập] [Gửi]`**; ảnh chọn/Ctrl+V/kéo thả (Peer fetch Bearer → `blob:` URL, không gắn token lên URL); lệnh `/viec` / `/task` (`^/(viec|task)(\s|$)`, bỏ dấu tiếng Việt, chống nhầm `/mnt/…` & `https://…`, tương thích IME).
  - **Điều phối song song:** chạy đồng thời `dev-backend` (`scope: ["backend/"]`) và `dev-frontend` (`scope: ["frontend/"]`) qua `delegate_to_cli(wait=false)` → `wait_delegate(job_ids=[...])`, 0 xung đột, 0 timeout, mọi tệp ≤142 dòng.
  - **Kiểm thử:** `rooms_attachments` (2/2), toàn bộ `rooms_*`, `--lib` (**79/79**), Frontend **72/72** (`typecheck`, `knip`, `build`), harness Chromium CDP (**24/24**) và `ui_gate.py` đều đạt.

## [0.32.1] — 28/12/2026
- **Thiết kế lại tab “Máy & Git” — 3 thẻ rõ ràng, 1 bộ nhãn tiếng Việt & 3 checkbox “Sau khi làm xong”:**
  - **Tách `gitModes.ts`, `GitFields.tsx`, `ProjectForm.tsx`, `teamsNodes.css`:** nguồn duy nhất cho nhãn tiếng Việt (*Chỉ lưu trên máy* / *Lưu + Đẩy nhánh riêng* / *Lưu + Đẩy nhánh + Tạo PR*) và helper `modeFromSteps`/`stepsFromMode`; đầy đủ `<label>`, lưới `2fr 1fr` (mobile 1 cột), chiều cao đồng nhất `32px` (mobile `40px`).
  - **3 checkbox nối tiếp “Sau khi làm xong”:** *Lưu commit trên máy* (luôn bật) · *Đẩy nhánh riêng (push)* · *Tạo Pull Request (PR)* (tự bật push khi tích); tương thích 100% backend (`local`/`branch`/`pr`).
  - **3 thẻ `.tm-panel` rõ ràng (`--surface` trên `--bg`, viền `--border`, không cắt popup mời):** **Máy Cascade đang nối** → **Git mặc định của phòng** (luôn rõ, cảnh báo nếu để trống URL) → **Kho Git phụ / Project** (ẩn form thêm, chỉ mở khi bấm **+ Thêm Project**; hỗ trợ luôn nút **Sửa** Project, Project đã lưu trữ xếp cuối & làm mờ; Member xem dạng chữ).
  - **Kiểm thử & ảnh thật:** giao mảng FE qua `delegate_to_cli(wait=false, scope=["frontend/"])` → `wait_delegate`; bổ sung `gitModes.test.mjs` (**68/68** Frontend tests), `typecheck`, `knip`, `biome lint src/teams`, `build` đạt; kiểm chứng ảnh Chromium Desktop (1280px, cả sáng/tối) & Mobile (390px) qua `ui_gate.py`.

## [0.32.0] — 28/12/2026
- **Bố cục Teams Room mới — Sidebar chỉ chọn Room, 3 tab ngang bên phải:**
  - **Tách `RoomTabs.tsx` & `teamsTabs.css`:** đặt tên Room, chấm trạng thái + số máy đang nối và 3 tab ngang (`role="tablist"`, phím mũi tên trái/phải) ngay đầu khung phải; luôn hiển thị cả khi `snap` đang tải. Tránh đụng lớp `.tm-head` của `terminal.css`, vùng chạm mobile `>=40px`.
  - **Gọn `RoomSidebar.tsx` & `TeamsView.tsx`:** xóa `.tm-nav { order: -1; }` gây hiểu nhầm "dùng chung"; sidebar trái chỉ còn tạo/tham gia, danh sách Room theo nhóm cục bộ và khối cuối **“Phòng đang chọn: {tên}”**; trên mobile nút `[Tên Room ▾]` nằm trong `.tm-head` mở danh sách phủ kín `.tm-body` (tự đóng cả khi chọn lại phòng đang mở).
  - **Gộp header & giữ tin nháp (`RoomPanel.tsx`, `RoomChat.tsx`, `MessageList.tsx`, `RoomNodesPane.tsx`, `MemberList.tsx`, `IssueBoard.tsx`):** bỏ `.tm-top` lặp (Desktop giữ **96px**, Mobile giảm **~225px → ~142px**); giữ `RoomChat` mounted (ẩn bằng `hidden`, cuộn lại tin mới nhất khi mở lại tab) để **không mất tin nháp**; chuyển nút Mời vào tiêu đề khối *Máy Cascade đang nối*; thu gọn *Git mặc định* thành 1 dòng khi Room đã có Project.
  - **Kiểm thử & ảnh thật:** giao mảng FE qua `delegate_to_cli(wait=false, scope=["frontend/"])` → `wait_delegate`; `typecheck`, `knip`, **67/67** Frontend tests, `build` đạt; qua cổng `ui_gate.py` với ảnh Chromium Desktop (1280px) & Mobile (390px) thật.

## [0.31.0] — 28/12/2026
- **Điều phối song song thật (`delegate_to_cli` async), Shared Cargo Target, Cổng UI cứng & Chip Bàn tròn:**
  - **Async delegate & khóa `scope` (`delegate_jobs.rs`, `delegate.rs`, `delegate_card.rs`, `delegate_scope.rs`, `delegate_wait.rs`, `delegate_worker.rs`, `delegate_forward.rs`):** giữ nguyên `POST /internal/delegate` mặc định đồng bộ (tương thích ngược `cli_dispatch`); thêm `async: true` trả ngay `{job_id, worker_id}` ngẫu nhiên, ghi thẻ `running` trước khi trả ID, mỗi job có `RunChannel` con (`attach_child`), lưu cả lỗi route/panic, semaphore `3 worker / 2 mỗi CLI`, khóa `scope` theo `cwd` thật (trùng scope ghi → `409`), gộp stream delta `100ms`; bổ sung `POST /internal/delegate/{wait,cancel}`.
  - **MCP & hướng dẫn phiên (`cascade_delegate_mcp.py`, `cascade_context_mcp.py`, `session/header.rs`):** thêm `wait=false` và `scope` cho `delegate_to_cli`, `wait_delegate(job_ids=[...])` chờ gom song song trong cùng lượt Lead (vì hết lượt hủy worker con).
  - **Shared cargo target & Cổng UI cứng (`scripts/cargo_check.sh`, `scripts/ui_gate.py`, `scripts/deploy_when_idle.py`):** dùng chung target với `flock` giữ **bên trong** container Rust (`--init`, `flock -w 240 -E 75`, `timeout 330`), đồng bộ bằng `cmp` + `cp` (không giữ mtime cũ chống test xanh giả); `ui_gate.py` kiểm ảnh Desktop/Mobile thật (magic bytes, `>5KB`) trong `.ai/REPORT-*.html` khi sửa `.tsx`/`.css`/font (hỗ trợ `--skip-ui-gate "lý do"`).
  - **Siết Bàn tròn & Chip mở nhanh (`crew_bridge.rs`, `lib.rs`, `CrewStatusChip.tsx`, `Topbar.tsx`, `crew.css`):** bỏ tự chuyển `proposed → active` khi PO chưa duyệt; dọn ghế kẹt `working` lúc khởi động server; thêm chip **"Bàn tròn chờ duyệt / đang chạy · X/Y ghế"** trên Topbar (bấm 1 lần mở thẳng side tab Crew).
  - **Kiểm thử:** `delegate_async` (**6/6**), `crew_bridge` (**3/3**), `crew_cleanup` (**2/2**) qua `cargo_check.sh` chỉ mất **13s**; Frontend **67/67** (`typecheck`, `knip`, `build`); Python **50/50** (gồm `test_ui_gate.py`, `test_context_mcp.py`).

## [0.30.0] — 28/12/2026
- **Cascade Teams — Multi-project theo Room, Map an toàn & chuyển nút Tổng quan lên Topbar:**
  - **Schema & Repo (`db/schema/rooms_projects.rs`, `db/rooms/{projects,local}.rs`):** thêm 3 bảng `team_room_projects`, `team_local_projects` (dùng chung cho Host lẫn Peer) và `team_local_rooms` (nhãn nhóm phòng cục bộ); thêm `team_issues.project_id` (rỗng = fallback Git Target của Room) và `team_issue_runs.target_json` (bản chụp Project + Git Target lúc nhận).
  - **API Host & Cục bộ (`api/rooms/{projects,local,host,snapshot,git}.rs`):** CRUD `/api/rooms/:id/projects` (`DELETE` trả `409` nếu đã có Issue, dùng lưu trữ `archived_at`); `PUT /api/rooms/local/{projects,group}` chỉ dùng phiên đăng nhập (không CORS, không gửi về Host); ẩn `workspace_id` của Host khỏi phản hồi gửi cho Member; `snapshot` thêm `projects`, WS thêm `project_upserted`/`project_deleted`; `GET /api/rooms` trả thêm `groups` và `local_projects`.
  - **Bảo mật & chống trùng nhánh (`rooms/git_target.rs`, `db/rooms/work/claim.rs`, `api/rooms/work/self_claim.rs`, `peer_runtime/self_claim.rs`):** bắt buộc có `git_repo_url` trừ khi `local`; đưa trọn 6 ký tự hex mã phòng vào tên nhánh chống trùng giữa các phòng; `effective_target` dùng chung trong transaction; Issue có Project bắt buộc có map ở **cả Host lẫn Peer** và bắt buộc gửi `expected_hash` (thiếu trả `409`); chặn `dispatch.rs` chạy Issue có Project.
  - **Frontend Teams Multi-project & UX (`api/roomProjects.ts`, `ProjectList.tsx`, `RoomGroupInput.tsx`, `TeamsView.tsx`, `IssueBoard.tsx`, `IssueDetail.tsx`, `SelfClaim.tsx`, `CreateIssueModal.tsx`):** quản lý Project & map thư mục cục bộ ngay trong *Máy & Git*; tạo/lọc Issue theo Project; chặn nhận việc kèm nút *Gắn thư mục* nếu thiếu map; gom phòng theo nhãn nhóm cục bộ ở sidebar trái.
  - **Đẩy nút Tổng quan về Topbar (`App.tsx`, `AppRail.tsx`, `Topbar.tsx`):** đặt nút Tổng quan sát bên trái nút Sáng/Tối, gọn `AppRail` còn 4 mục trên mobile, và gộp phím tắt `Ctrl+Shift+B` gọi chung `toggleOverview` (`App.tsx` 149 dòng).
  - **Kiểm thử:** bổ sung `backend/tests/rooms_projects.rs` và `rooms_projects_peer.rs`; toàn bộ **23/23** `rooms_*` tests, **67/67** Frontend tests (`typecheck`, `knip`, `build`), và **46/46** Python tests đều đạt.

## [0.29.0] — 28/12/2026
- **Cascade Teams v2 — Tinh gọn, Vá bảo mật & Ngừng luồng Agent cũ (Hướng A):**
  - **Sửa trục bảo mật `is_remote_run` theo nguồn nội dung (`api/rooms/ping_run.rs`, `api/rooms/work/self_claim.rs`):** Host tự chạy `@ping` hoặc tự nhận Issue có nội dung/bình luận từ Member khác đều gắn `is_remote_run: true` để cắt token nội bộ và thư mục `shared`.
  - **Nâng cấp `content_hash` v2 chống TOCTOU & tương thích Host 0.28 (`rooms/git_target.rs`, `db/rooms/work/peer.rs`, `claim.rs`, `peer_runtime/{self_claim,pings}.rs`, `api/roomV2.ts`):** SHA-256 trên mảng JSON chuẩn `["v2", kind, room_id, id, title, body, project_id, repo, base, push_mode]`, tính tại backend Peer từ dữ liệu UI đã hiển thị (`Seen`); khóa Issue + so hash trong 1 transaction; `@ping` khóa ở DB Peer và trả 409 riêng khi đã trả lời; Peer tự kiểm lại sau khi nhận từ Host 0.28.
  - **Sửa 3 lỗi có sẵn trong `peer_runtime` & tách helper phần giữa (`job.rs`, `approve.rs`, `watch.rs`, `ping_store.rs`):** ghi `team_local_runs` trước khi gọi CLI, không bỏ qua kết quả `watch::report`, đặt lại trạng thái ping cục bộ khi Peer khởi động lại kèm khóa riêng từng lần thử (`pa_*`).
  - **Ngừng hẳn luồng Agent cũ & Auto-claim 24h (`scheduler/room_run.rs`, xóa `peer_runtime/auto.rs`):** giữ nguyên Lịch chạy (Schedule) tạo Issue vào Room; đã kiểm DB live không còn `team_agents`/`schedules.agent_id` đang dùng; giữ DDL cũ để tương thích DB cũ.
  - **Gỡ API legacy `/tasks` & bộ lọc đa kênh UI (xóa `api/rooms/tasks.rs`, `db/rooms/tasks.rs`, cập nhật `RoomChat.tsx`, `rooms.ts`, `roomEvents.ts`):** giữ DDL `team_tasks` và **không DROP `team_channels`** (tránh `ON DELETE CASCADE` xóa tin nhắn); giữ `channels` trong snapshot thêm 1 bản cho tương thích Peer 0.28 và hiển thị mọi tin cũ trên 1 kênh Chat chung duy nhất.
  - **Kiểm thử:** bổ sung `backend/tests/rooms_hardening.rs` và `rooms_hardening_peer.rs`; toàn bộ 18/18 `rooms_*` tests, 67/67 Frontend tests (+ `typecheck`, `knip`, `build`), và 46/46 Python tests đều đạt.

## [0.28.2] — 25/12/2026
- **Gia cố hệ thống sau audit thực tế của Claude (`dev-qa`):**
  - **Hủy worker con ở nhánh lỗi (`orchestrator/failover.rs`):** 3 nhánh thoát lỗi (`rate_limited`, `fatal`, `Err`) gọi `ch.cancel()` và giữ thẻ worker (ghi `cancelled`) trước khi lưu, chặn tuyệt đối worker chạy ngầm khi lượt chính lỗi.
  - **Escape thẻ `[CASCADE_WORKERS]` lồng nhau (`db/worker_cleanup.rs`, `worker_repo.rs`, `turn_end.rs`):** tạo `format_workers_block` escape cả thẻ mở và đóng bằng `\/` (chuẩn JSON RFC 8259), chống vỡ hiển thị khi nội dung worker nhắc chính tên thẻ; bổ sung test trong `backend/tests/worker_cleanup.rs`.
  - **Thu dọn tiến trình `agy` & cache lỗi quota ngắn (`quota/agy_usage.rs`, `collector.rs`):** chạy probe `agy` qua `reap::capture` (`setsid` + kill group + `wait()`); khi cả 3 CLI không trả live probe thì chỉ cache 30s thay vì 5 phút.
  - **Chống restart cắt ngang worker (`scripts/deploy_when_idle.py`):** `busy()` kiểm tra thêm tiến trình `claude -p`, `agy -p`, `codex exec` trong container `cascade` (bổ sung `test_deploy_cleanup.py` — 46/46 Python tests đạt).
  - **Hoàn thiện UX cuộn chat & quota (`MessageList.tsx`, `useAppData.ts`):** nhận biết cử chỉ cuộn/vuốt lên lập tức (kể cả dưới 80px), phân biệt tin `user` tạm (`pending`) tránh kéo xuống khi nạp lại sau 2,5s; quay lại tab sau 5 phút tự làm mới quota ngay (68/68 Frontend tests đạt).

## [0.28.1] — 25/12/2026
- **Tối ưu CPU & Dứt điểm Zombie `[codex] <defunct>` (`quota/collector.rs`, `cli_probes.rs`, `reap.rs`, `useAppData.ts`, `casaos-compose.yml`, `install/compose.yml`):** tăng cache TTL & nhịp poll quota từ 60s lên **300s (5 phút)** và ngừng poll khi ẩn tab; chạy tiến trình dò quota trong process group riêng (`setsid`), dừng cả nhóm và `wait()` thu dọn trong 2s; bật `init: true` cho Docker container để PID 1 tự reap mọi tiến trình zombie.
- **Sửa thẻ Điều phối đôi bị kẹt "Đang chạy" (`orchestrator/turn_end.rs`, `db/worker_cleanup.rs`, `lib.rs`, `workerRuns.ts`, `AiBody.tsx`):** khi lượt chính kết thúc mà vẫn còn worker `running`, tự chốt worker sang `cancelled` và gọi `ch.cancel()` diệt tiến trình mồ côi; tự dọn các `[CASCADE_WORKERS]` kẹt `running` lúc khởi động server; UI chuẩn hóa hiển thị *Đã dừng* cho worker của tin nhắn đã kết thúc (bổ sung `backend/tests/worker_cleanup.rs` — 213/213 Rust tests đạt).
- **Sửa thanh chat không focus xuống tin mới nhất (`frontend/src/chat/MessageList.tsx`):** theo dõi ID của tin `user` cuối cùng (khắc phục lỗi `sendTurn` chèn `[user, assistant]` cùng lúc), gắn `ResizeObserver` trên cả `.chat` và `.chat-col`, dùng cờ chống `onScroll` ghi đè khi cuộn tự động, và thêm `activeThread?.id` + `requestAnimationFrame` khi đổi thread (68/68 Frontend tests đạt).

## [0.28.0] — 25/12/2026
- **Tinh gọn Project Teams (Teams v2 — Multi-Cascade Chat, Git Target Push & Tự chủ CLI):**
  - **Cấu hình Git Target trên Room (`api/rooms/git.rs`, `rooms/git_target.rs`, `GitTargetForm.tsx`):** thêm `git_repo_url`, `git_base_branch` (mặc định `main`) và `git_push_mode` (`branch` = tự push nhánh `teams/<code>`, `pr` = push & tạo PR, `local` = chỉ commit cục bộ); tự dò `git remote get-url origin` khi Host tạo Room từ Project có sẵn; tự chèn chỉ dẫn push vào prompt khi máy nhận việc chạy.
  - **Kênh Chat chung đa máy `@ping`/rep & đồng bộ `after_seq` (`api/rooms/chat.rs`, `ping_run.rs`, `peer_runtime/chat_poll.rs`, `pings.rs`, `RoomChat.tsx`, `MessageItem.tsx`):** thêm `seq`, `target_member_id`, `reply_to_id`, `ping_status` (`sent → acked → working → replied`), `commit_sha` trên `team_messages`; Peer Poller kéo bù qua `GET /messages?after_seq=last_seen_seq` kể cả khi đóng tab, tự gửi ACK và cho phép bấm *Trả lời (Rep)* hoặc *Để máy này tự làm* ngay trên tin bị ping.
  - **Bỏ UI tạo Agent thừa & Self-claim tự chủ CLI `auto` (`api/rooms/work/self_claim.rs`, `peer_runtime/self_claim.rs`, `SelfClaim.tsx`, `RoomNodesPane.tsx`):** rút gọn Teams còn 3 mục sạch (**Chat chung** · **Bảng việc** · **Máy & Git**); bất kỳ máy Cascade nào đều có thể bấm *Máy này nhận làm* trên Issue mở với CLI mặc định `auto` (Orchestrator cục bộ tự chọn CLI theo quota, hoặc chủ máy chủ động đổi CLI); bổ sung `rooms_v2_chat_git.rs`, `rooms_v2_peer.rs` và `frontend/tests/roomsV2.test.mjs` (66/66 Frontend tests đạt).

## [0.27.0] — 25/12/2026
- **Cascade Teams Pha 3 — Tự động hóa có kiểm soát (Hoàn tất trọn 3 Pha Multica 1:1):**
  - **Auto-claim an toàn có trần 24h (`rooms/peer_runtime/auto.rs`, `config.rs`, `AgentFields.tsx`, `agentRules.ts`):** bật Auto-claim bắt buộc khóa chế độ ở `plan` hoặc `edit` (backend từ chối `400` nếu chọn `auto`/`turbo`), giới hạn trần lượt chạy trong 24h (`daily_limit`, mặc định 20), tự giữ nguyên ở Inbox khi chạm trần; bổ sung endpoint cục bộ `GET/PUT /api/rooms/peer/agents/:joined_id/:agent_id` gắn theo đúng phòng đã tham gia.
  - **Lịch chạy tạo Issue trong Teams Room (`scheduler/room_run.rs`, `worker.rs`, `ScheduleForm.tsx`, `ScheduleRoomFields.tsx`):** mở rộng `schedules` thêm `room_id` & `agent_id` — khi đến giờ chạy, lịch tự tạo Issue mới trong Room và khởi chạy Agent tương ứng (Host chạy ngay, Peer đẩy `queued`), lưu mã Issue vào `schedule_runs.summary`.
  - **`@mention` gợi ý đánh thức Agent chống vòng lặp (`api/rooms/work/mention.rs`, `dispatch.rs`, `MentionBar.tsx`, `IssueComments.tsx`):** gõ `@` hoặc bấm nút `@` trong bình luận Issue hiện gợi ý Agent để chọn tường minh (`mention_agent_ids`); chặn tuyệt đối vòng lặp Agent gọi Agent (`author_is_agent`), Member chỉ đánh thức được Agent của mình; bổ sung `backend/tests/rooms_phase3.rs` (208/208 Rust tests đạt) và `frontend/tests/phase3.test.mjs` (65/65 Frontend tests đạt).

## [0.26.0] — 25/12/2026
- **Cascade Teams Pha 2 — Federated Peer Runtime (Kéo hàng đợi HTTPS, Lease nguyên tử & Duyệt theo Content Hash):**
  - **Backend Host Peer APIs & Lease Sweep (`db/rooms/work/peer.rs`, `api/rooms/work/peer_queue.rs`):** giao việc cho Agent thuộc máy Peer tạo Run `queued` (không chạy trên Host); thêm `GET /runs/queued`, `POST /runs/:rid/claim` (1 câu UPDATE nguyên tử có `lease_until = 90s`, tranh chấp trả `409`), `POST /runs/:rid/progress` (gia hạn lease + trả cờ `cancel_requested`), `POST /runs/:rid/finish` (lưu Artifact bền có sanitize HTML + đẩy `in_review`); quét hết hạn lease mỗi 30s (chuyển `failed`, không tự chạy lại).
  - **Backend Peer Poller & Cách ly Run từ xa (`rooms/peer_runtime/*`, `threads.is_remote_run`, `failover.rs`, `context_bridge.rs`):** vòng lặp nền 12s/lần kéo việc qua HTTPS (token gửi qua stdin, không nằm trên URL) vào `team_peer_inbox` kể cả khi đóng trình duyệt; duyệt tay theo SHA-256 `content_hash` (nội dung đổi sau khi xem trả `409`); Run từ máy khác cắt `CASCADE_INTERNAL_TOKEN`, không gắn thư mục `shared`, không gắn MCP và chặn delegate lồng; bổ sung `tests/rooms_peer_runtime.rs` (toàn bộ 205/205 Rust tests đạt).
  - **Frontend Peer Approval Inbox (`api/peerInbox.ts`, `PeerApprovalList.tsx`, `RoomInbox.tsx`, `IssueRuns.tsx`):** tab Inbox hiển thị việc từ Host chờ duyệt kèm mã băm kiểm chứng, chọn Project cục bộ / CLI / Chế độ (mặc định an toàn `plan`, cảnh báo khi chọn `auto`), nút *Nhận & Chạy* + *Mở phiên chạy*; `IssueRuns` hiển thị nhãn `(Máy này)` / `(Máy Peer)` và nút *Hủy* khi `queued`; bổ sung `tests/peerInbox.test.mjs` (60/60 Frontend tests đạt).

## [0.25.0] — 25/12/2026
- **Cascade Teams Pha 1 — Issue Workspace theo chuẩn Multica 1:1 (chạy thật trên Host):**
  - **Backend Schema v2, Quyền & Run Engine (`db/schema/rooms_v2.rs`, `db/rooms/work/*`, `api/rooms/work/*`, `api/rooms/members.rs`):** tạo 6 bảng mới (`team_issues`, `team_agents`, `team_local_agents`, `team_issue_runs`, `team_local_runs`, `team_artifacts`) kèm di trú 1 lần từ `team_tasks` (giữ tương thích ngược `0.24.x`); bổ sung thu hồi từng Member (`revoked_at`, `DELETE /api/rooms/:id/members/:mid`); hỗ trợ đầy đủ Issues 5 cột (`backlog`, `todo`, `in_progress`, `in_review`, `done`, mã `PREFIX-N`), Comments theo Issue, Agents cục bộ (CLI/Tier/Skills), Artifact HTML lưu bền có CSP sandbox, và khởi chạy Run thật trên Host (`POST /issues/:iid/runs` → worktree + `start_turn` → tiến độ gộp 2s/lần → dừng bằng Cascade Stop → tự chuyển `in_review`, chỉ con người mới chuyển `done`); bổ sung integration tests `rooms_issues.rs` và `rooms_runs.rs`.
  - **Frontend Multica 4 phân khu (`frontend/src/teams/*`, `api/roomIssues.ts`):** tái thiết kế `TeamsView` theo 4 mục **Inbox** · **Issues** (Kanban 5 cột + List + lọc + kéo từ Kanboard) · **Agents & Máy chạy** (gắn `/api/skills`, quản lý & thu hồi Member) · **Chung**; thêm trang **Chi tiết Issue** với nút *Giao Agent chạy* / *Dừng* / *Mở phiên chạy* (nhảy thẳng Thread cục bộ) / *Duyệt → Done*, xem Artifact bền (hỗ trợ cả sandbox cho Peer) và Comments riêng; bổ sung `tests/roomIssues.test.mjs` (55/55 Frontend tests đạt).

## [0.24.3] — 25/12/2026
- **Tự dọn & thu gọn phiên Bàn tròn cũ/đã xong:**
  - **Backend (`db/crew_repo/read.rs`, `api/integrations/crew_bridge.rs`, `orchestrator/failover.rs`):** tự động hủy đề xuất `proposed` quá 2 giờ không kích hoạt; tự động chốt phiên `active` sang `done` khi lượt chính hoàn tất (`complete`) và không còn ghế nào đang chạy (`working`); bổ sung test `backend/tests/crew_cleanup.rs` (58/58 bộ test Rust đạt).
  - **Frontend (`CrewPane.tsx`, `CrewPlanCard.tsx`, `crewPanel.css`):** phiên `done`/`cancelled` không còn bung đầy bảng & vòng tròn SVG cũ mà hiện trạng thái sạch sẽ kèm mục lịch sử thu gọn `<details>` để xem lại khi cần; thêm nút `×` nhỏ trên góc thẻ đề xuất `proposed` để ẩn nhanh bằng tay.

## [0.24.2] — 25/12/2026
- **Nâng cấp Bàn tròn (Crew): Duyệt qua Chat, Tự đồng bộ Live & Nhật ký làm việc rõ ràng:**
  - **Backend Crew Live Bridge (`api/integrations/crew_bridge.rs`, `db/crew_repo/post.rs`, `delegate.rs`, `target_dispatch.rs`):** khi PO duyệt qua chat và Lead bắt đầu giao việc (`delegate_to_cli`) hoặc gửi `crew_send` (`assign`/`handoff`/`thinking`), phiên Bàn tròn tự chuyển từ `proposed` sang `active`; ghế tương ứng tự sáng `working`, cập nhật `thinking_summary` live theo nhịp 1.5s (hiển thị tool/suy nghĩ hiện tại), tự lọc `[CASCADE_THINKING]` và tự ghi nhật ký `Giao việc` (`assign`) / `Bàn giao` (`handoff`) vào `crew_messages` khi bắt đầu & kết thúc; bổ sung 3 integration tests (`backend/tests/crew_bridge.rs`).
  - **Frontend Bàn tròn (`CrewPlanCard.tsx`, `CrewLogBox.tsx`, `crewLog.ts`, `useCrew.ts`):** bỏ 2 nút thừa *Duyệt & Chạy* và *Hạ về Orchestrator* (thẻ `proposed` chỉ hiện bảng đề xuất kèm gợi ý duyệt qua chat); tách riêng khối **Trạng thái ghế** và **Nhật ký làm việc** có mốc giờ VN (`HH:MM:SS`), badge phân loại (*Giao việc / Bàn giao / Sửa lỗi / Leo thang / Hoàn tất*) và bấm mở rộng xem trọn nội dung; rút ngắn nhịp poll xuống `1.5s`; bổ sung 4 unit tests (`frontend/tests/crewLog.test.mjs`, tổng 50/50 Frontend tests đạt).

## [0.24.1] — 25/12/2026
- **Gắn sâu Project đã có vào Cascade Teams Room (`frontend/src/teams/*`, `sidebar/*`):**
  - **Mở / Tạo nhanh Teams Room từ Sidebar Project (`ProjectMenu.tsx`, `TeamsView.tsx`, `CreateRoomModal.tsx`):** thêm mục **Teams Room** trong menu `⋮` của từng Project — mở thẳng Room của Project nếu đã có, hoặc mở ngay hộp thoại Tạo Room đã điền sẵn Project và tên phòng.
  - **Gắn báo cáo HTML 1 bấm từ Project (`ProjectReportPicker.tsx`, `MessageForm.tsx`):** trong thanh đính kèm (`⎇`) của khung chat Room, thêm nút **Chọn báo cáo Project** liệt kê `.ai/REPORT-*.html` & `.ai/PLAN-*.html`, bấm chọn tự gọi `POST /api/shares` tạo link `/r/<token>` và tự điền nhánh Git hiện tại nếu ô đang trống.
  - **Kéo thẻ việc từ Kanboard (`KanboardImportPicker.tsx`, `RoomTasksPane.tsx`):** với Project có gắn Kanboard, thêm nút **Kéo từ Kanboard** ở đầu Bảng việc chung để nhập nhanh thẻ việc vào Room kèm chống trùng `#<id>`; bổ sung unit test `frontend/tests/roomTools.test.mjs` (46/46 Frontend tests đạt).

## [0.24.0] — 25/12/2026
- **Cascade Teams Room (Federated Room — GĐ2 & GĐ3):**
  - **Backend Room Engine & WebSocket (`db/schema/rooms.rs`, `db/rooms/*`, `rooms/hub.rs`, `api/rooms/*`):** mỗi Cascade vừa có thể làm **Host Room** (tạo phòng cho Project, sinh mã mời `TEAM-XXXX-XXXX` có hạn, xoay mã mời, quản lý kênh/tin nhắn/bảng việc) vừa có thể làm **Member** kết nối tới Host khác bằng `Room URL + Invite Code` (cấp `peer_token` lưu SHA-256, bật CORS cho peer endpoints, chống brute-force mã mời 5 lần/15 phút, chặn `javascript:` trên `report_url`, ẩn `invite_code` với Member). WebSocket `/ws/rooms/:id` đồng bộ realtime presence (hỗ trợ nhiều tab), kênh mới, tin nhắn và bảng việc chung; bổ sung integration test `backend/tests/rooms_flow.rs` (195/195 Rust tests đạt).
  - **Giao diện Teams Room tách biệt (`frontend/src/teams/*`, `api/rooms.ts`, `AppRail.tsx`):** thêm mục **Teams** trên thanh điều hướng chính tách biệt rõ với chat cá nhân — cột trái quản lý danh sách Room (Host & Đã tham gia), nút **+ Tạo Room** / **Tham gia Room**, danh sách kênh `#` và thành viên online/offline kèm nhãn máy & CLI; khung giữa chat realtime có thẻ nhánh Git, link báo cáo HTML và nút **Mời (Chép URL & Mã mời)**; khung phải là **Bảng việc chung** đồng bộ live. Bổ sung unit test `frontend/tests/rooms.test.mjs` (42/42 Frontend tests đạt).

## [0.23.0] — 25/12/2026
- **Đăng nhập Passkey làm gốc, Khôi phục không cần Terminal & Quản trị Bảo mật:**
  - **Màn hình Đăng nhập (`AuthGate.tsx`, `PasskeyLogin.tsx`, `RecoveryPanel.tsx`, `OAuthLogin.tsx`):** thêm nút **Đăng nhập bằng Passkey** (WebAuthn ES256) trên cùng khi đã đăng ký; nút đăng nhập/khôi phục tùy chọn qua **GitHub (Device Flow)** / **Google (OAuth 2.0)**; đặt nút **"Quên mật khẩu / Khôi phục truy cập?"** dễ thấy ngay trên màn Login (và cả bước TOTP) mở hướng dẫn trực quan 2 cách không cần SSH: kéo-thả/nhập tệp `Cascade-Recovery-Key.txt` (8 mã 1 lần) hoặc tạo tệp rỗng `RESET_AUTH` trong *CasaOS → Files → `/DATA/AppData/cascade/`* (giữ nguyên 100% dự án & dữ liệu).
  - **Tab Bảo mật trong Quản trị (`AdminView.tsx`, `SecurityPage.tsx`):** đăng ký/xóa nhiều Passkey, tạo lại & tải/chép tệp `Cascade-Recovery-Key.txt`, cấu hình & liên kết/gỡ tài khoản GitHub/Google tùy chọn.
- **Sửa nút Dừng (Stop) hủy đồng bộ toàn bộ Worker bên trong (Cascade Stop):**
  - **Backend (`stream.rs`, `cancel.rs`, `process.rs`, `delegate.rs`, `target_dispatch.rs`, `turn_end.rs`, `failover.rs`):** thêm cơ chế lan truyền tín hiệu hủy phân tầng (`attach_child` + `send_replace(true)`), chống race condition khi worker sắp spawn (`*cancel_rx.borrow()` + `wait_for`), chạy handler delegate trong `tokio::spawn` để vẫn dọn dẹp và lưu trạng thái `cancelled` khi MCP dừng cùng CLI cha, giữ nguyên thẻ worker khi lượt cha bị Dừng; bổ sung 3 integration tests (`tests/stop_cascade.rs`).
  - **Frontend (`types.ts`, `workerRuns.ts`, `useChatStream.ts`, `vi.ts`):** bổ sung trạng thái `"cancelled"` (*Đã dừng*) và cập nhật lạc quan ngay khi bấm Dừng; thêm unit test `tests/workerCancel.test.mjs`.

## [0.22.0] — 25/12/2026
- **Cascade Unified Scheduler cho cả 3 CLI (`agy`, `claude`, `codex`):**
  - **Backend Engine & API:** thêm bảng `schedules` và `schedule_runs` (`db/schema/schedules.rs`), parser cron 5 trường theo giờ VN UTC+7 (`scheduler/cron.rs`), vòng lặp nền 30 giây (`scheduler/worker.rs`) chống chạy chồng (`skip_if_running`), tự tạm dừng sau 3 lỗi liên tiếp, hỗ trợ chế độ tạo Thread mới (`new`) hoặc nối tiếp Thread cố định (`reuse`) và xoay vòng quota `auto`/failover 429; bổ sung REST API `/api/schedules*` và internal routes `/internal/schedules/*` (`api/integrations/schedules.rs`).
  - **MCP Tools cho 3 CLI:** thêm `cascade_schedule_mcp.py` (3 tool `schedule_create`, `schedule_list`, `schedule_manage` gắn vào `cascade_context_mcp.py`) kèm ràng buộc không vượt quyền `execution_mode` của chat gọi và hướng dẫn trong `session/header.rs`.
  - **UI Quản trị Lịch chạy:** thêm tab thứ 5 **Lịch chạy** trong `AdminView` (`SchedulesPage.tsx`, `ScheduleForm.tsx`, `schedules.css`) với preset cron nhanh, Bật/Tắt, Chạy ngay, Sửa/Xóa và lịch sử chạy kèm nút mở thẳng Thread kết quả.

## [0.21.8] — 25/12/2026
- **Tối ưu thời gian build & deploy Cascade:**
  - `.dockerignore`: bổ sung `.cache` và `.ai` để không đẩy hàng trăm MB tệp tạm vào Docker build context.
  - `backend/Cargo.toml` & `Dockerfile`: chuyển `lto = "thin"`, `codegen-units = 4` (tận dụng 4 nhân N200) và tách bước cache dependency Rust trong `backend-builder`.
  - `scripts/fast_build.py` & `scripts/deploy_when_idle.py`: thêm luồng build incremental trên NAS (cache `.cache/release-target` + `.cache/cargo-registry` với `cascade-rust-dev:git`, build frontend ra `.cache/deploy-stage/static`, đóng gói layer mỏng lên `cascade-app:latest`), tự lùi về full `docker build` khi `Dockerfile` thay đổi.

## [0.21.7] — 25/12/2026
- **Sửa lỗi mất tin nhắn mới nhất khi hội thoại vượt quá 100 tin:** `settings_repo::list_messages` & `thread_actions::list_messages` khi không truyền `cursor` (mở chat mặc định) nay truy vấn `N` tin **mới nhất** (`ORDER BY seq DESC LIMIT N+1` rồi đảo về `seq ASC`, cắt phần dư cũ nhất ở đầu) thay vì lấy 100 tin cũ nhất (`seq 1..100`) làm ẩn các tin từ `seq 101` trở đi (như thread `[Wedding] Lead` có 108 tin); bổ sung test `message_pagination.rs`.

## [0.21.6] — 24/12/2026
- **Tối ưu tốc độ mở báo cáo HTML ở Local:**
  - Frontend ([FilePane.tsx](frontend/src/overview/FilePane.tsx), [htmlBridge.ts](frontend/src/overview/htmlBridge.ts)): thêm cache RAM 24 ảnh trong `htmlBridge.ts`, bỏ qua quét bất đồng bộ khi HTML không có ảnh nội bộ, và chỉ gán `srcDoc` **1 lần duy nhất** sau khi nạp xong ảnh (tránh hủy & dựng lại `<iframe>` 2 lần).
  - Backend ([files.rs](backend/src/api/integrations/files.rs), [raw_image.rs](backend/src/workspace/raw_image.rs)): bọc đọc tệp trong `tokio::task::spawn_blocking`; bổ sung `ETag` (từ `len` + `mtime`) và `Cache-Control: private, max-age=60, must-revalidate` (trả `304 Not Modified`) cho `GET /api/files/raw`.

## [0.21.5] — 24/12/2026
- **Tối ưu tốc độ tạo link Share & gửi ảnh lên Chat (giảm tải qua Cloudflare Tunnel):**
  - **Tạo link Share phía Server:** `POST /api/shares` nhận `html` tùy chọn và `workspace_id`; khi không gửi `html`, `share/pack.rs` tự đọc báo cáo và nhúng ảnh nội bộ trực tiếp trên ổ đĩa NAS, `ShareBar.tsx` chỉ gửi ~150 byte thay vì tải ảnh về trình duyệt rồi đẩy ngược 1–4 MB JSON; sửa `sanitize_html` (`share/repo.rs`) chọn vị trí sớm nhất giữa `/mnt/` và `/DATA/` và bỏ qua chuỗi `data:`.
  - **Gửi ảnh lên Chat:** thêm `imageCompress.ts` tự nén ảnh `> 300 KB` (trừ GIF/SVG) sang WebP `<= 1920px`; `uploadQueue.ts` + `AttachmentBar.tsx` + `threads.ts` hiện thumbnail ngay lập tức, upload song song tối đa 3 tệp kèm thanh `%` tiến độ qua `XMLHttpRequest`.
  - **Tải đính kèm:** `attachment_routes.rs` chuyển sang `tokio::fs` và trả `Cache-Control: private, max-age=86400, immutable` + `ETag` (`304 Not Modified`).

## [0.21.4] — 24/12/2026
- **Trần P2P 2 vòng chỉ chặn `bugfix` & Ghi usage `delegate_to_cli` & Quota thật trên Bàn tròn:**
  - `crew_repo.rs::post_message` chỉ đếm/leo thang `bugfix` (vòng 3 mới leo thang `Arthur`), cho `handoff` luôn đi qua, chặn tin nhắn khi phiên đã `done`/`cancelled` và chặn `done` khi phiên còn `proposed`; cập nhật mô tả `crew_send` (`cascade_crew_mcp.py`) và bổ sung test trong `crew_flow.rs`.
  - `delegate.rs` & `target_dispatch.rs` ghi `cli_usage_events` cho các lượt được giao (kể cả qua thread vai trò) để `CrewUsageBar` cộng đủ usage; `latest_models` bỏ qua dòng worker để tránh lệch cảnh báo ngữ cảnh chat gốc.
  - Bỏ `%` giả `est_quota_pct`; `crew_repo/quota.rs` trả `cli_quotas` đọc từ ảnh chụp DB (`h5_used_pct`, `week_used_pct`, `stale`, `cooldown_until`, `over_threshold`) để `CrewPlanCard.tsx` & `CrewUsageBar.tsx` hiển thị quota thật từng CLI.

## [0.21.3] — 24/12/2026
- **Mở xem & Chép lại link trong Quản trị Link chia sẻ:** bổ sung cột `token_enc` trong `shared_reports` (`HMAC-SHA256(master_key, id)` tại `share/seal.rs`), `GET /api/shares` trả thêm `url` (`/r/<token>`, trả `null` với link cũ trước 0.21.3); thêm nút **Mở xem** và **Chép link** (kèm phản hồi *Đã chép*) tại `SharesPage.tsx`.

## [0.21.2] — 24/12/2026
- **Trang quản lý Link chia sẻ:** thêm tab **Link chia sẻ** trong `AdminView` (`SharesPage.tsx` + `shares.css`) để tìm kiếm, làm mới và thu hồi từng link hoặc **Thu hồi tất cả** (`DELETE /api/shares` ở `share/mod.rs`, `revoke_all` ở `share/repo.rs`, `evict_all` ở `share/guard.rs`); chỉ quản lý các link đã được bấm chia sẻ từ chat, kiểm chứng 2/2 test `share_flow`.

## [0.21.1] — 24/12/2026
- **Siết điều phối chủ động & Lưới an toàn `[CASCADE_SOLO]`:** cập nhật `ORCH_HINT` (`header.rs`) bắt buộc giao ≥1 mảng qua `delegate_to_cli` khi chạm `>=4` tệp mã hoặc `>=2` mảng (không giao phải ghi `Tự làm vì: …`); `cli_budget.rs` + `cascade_context_mcp.py` nhận `caller_cli`/`dispatch_depth`, tính `cooldown_until` vào `warn` và trả `recommended_cli` + `next_action`; `turn_end.rs` + `SoloCard.tsx` gắn thẻ gợi ý **"Giao review cho codex"** khi sửa `>=6` tệp mã không có worker.

## [0.21.0] — 24/12/2026
- **Chia sẻ nhanh Báo cáo HTML 48h (0 mật khẩu · chống DDoS):** thêm `api/integrations/share/` (`POST /api/shares`, `GET/DELETE /api/shares`, `GET /r/:token`) lưu snapshot tĩnh sau khi che đường dẫn `/mnt/`/`/DATA/`, cache RAM LRU + `ETag`, rate limit **20 req/phút/IP** + Circuit Breaker **300 req/phút/link**, header `CSP sandbox` + `X-Robots-Tag: noindex`; thêm nút **Chia sẻ** (`ShareBar.tsx`) tạo link 48h và tải `.html` tự chứa trong `FilePane.tsx`.

## [0.20.12] — 24/12/2026
- **Giữ dấu `/` đầu cho đường dẫn tuyệt đối trong báo cáo HTML:** sửa `resolveReportRef` tại `overview/htmlBridge.ts` giữ `/` đầu khi mở báo cáo bằng đường dẫn tuyệt đối từ khung Chat, tránh tìm sai ảnh rời; bổ sung test trong `htmlBridge.test.mjs`.

## [0.20.11] — 24/12/2026
- **Nâng trần đọc tệp báo cáo HTML & ảnh:** `file_reader.rs` nâng trần riêng cho `.html/.htm` lên **4 MB / 6000 dòng** (thay vì cắt 256 KB như code thường) và ảnh raw lên **10 MB**, giữ nguyên trần 256 KB / 1500 dòng cho tệp mã; thêm test trong `file_reader_tests.rs`.

## [0.20.10] — 24/12/2026
- **Tự đóng phiên Bàn tròn `proposed` cũ khi lập phiên mới:** `crew_repo::propose` tự chuyển các phiên `proposed` trước đó của cùng thread sang `cancelled` trước khi tạo phiên mới (kiểm chứng trong `crew_internal.rs`).

## [0.20.9] — 24/12/2026
- **Tự chốt Bàn tròn & Mở quyền `get_cli_budget`/`crew_*` khi dispatch chéo:** `crew_repo::post_message` + `crew::do_message` tự chuyển session sang `done` (và ghi bình luận Kanboard) khi `Arthur` gửi `kind="done"`; `target_dispatch.rs` giữ `internal_token` ở `dispatch_depth=1` để dùng `get_cli_budget`/`crew_*`, còn `delegate.rs` chặn `delegate_to_cli` lồng nhau; nới `shared/tools/html_report/check.py` cho ảnh tương đối trong `.ai/`.

## [0.20.8] — 24/12/2026
- **Sửa hiển thị ảnh trong báo cáo HTML trên Safari/sandbox:** chuyển `blob:` sang `data:` URL trong `htmlBridge.ts` (khắc phục lỗi sandbox opaque origin chặn `blob:`) và bỏ giải đường dẫn lặp `.ai/.ai/` khi bấm thumbnail (`FilePane.tsx`).

## [0.20.7] — 24/12/2026
- **Xem ảnh trực tiếp trong Báo cáo HTML & Mở tại chỗ (Không Popup):** thêm `overview/htmlBridge.ts` và nâng cấp `FilePane.tsx` tự nạp ảnh nội bộ (`blob:` URL) vào `srcDoc` + cầu nối `postMessage` mở ảnh/tệp ngay trong khung phải kèm nút **← Quay lại** (`htmlBridge.test.mjs`).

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

## Cũ hơn
- Bản 0.12: `docs/changelog-0.12.md`. Bản 0.11: `docs/changelog-0.11.md`. Bản 0.10: `docs/changelog-0.10.md`. Bản 0.8–0.9: xem lịch sử Git. Bản 0.5–0.7: `docs/changelog-0.5-0.7.md`. Bản 0.4: `docs/changelog-0.4.md`. Bản 0.3 trở về trước: `docs/changelog-0.3.md`.
