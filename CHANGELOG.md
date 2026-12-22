# Changelog — Cascade

Mỗi phiên bản phải có một mục ở đây trước khi deploy. Giờ ghi theo giờ Việt Nam.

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

## [0.10.2] — 20/12/2026
- Chuyển động mượt & hiệu năng chat dài theo Orca (giai đoạn 3): thêm token `--dur-1/2/3`, `--ease-out`, tin mới mờ dần trượt 4px, `content-visibility: auto`, trượt khung phải, hiệu ứng ánh sáng lướt cho bước công cụ đang chạy, View Transitions khi đổi chat (tắt hết khi chọn giảm chuyển động).
- Bước công cụ (`ToolLog`) tự mở khi đang chạy và mặc định thu gọn 1 dòng khi đã xong.
- Sửa lỗi deploy `0.10.1`: bỏ cờ `DOCKER_BUILDKIT=1` (vì docker CLI tĩnh trong container không có plugin `buildx`), giữ `KEEP_BUILD_CACHE=20GB` và `--filter until=48h`.

## [0.10.1] — 20/12/2026
- Responsive 3 mức theo Orca (giai đoạn 2): màn `769–1279px` khung phải phủ lên chat thay vì ép chat; mobile `≤768px` khung phải toàn màn hình, nút topbar/tab tối thiểu 38–40px, quota thu thành chấm màu, thêm container query cho `.main`.
- Tách bundle JS (lazy-load `OverviewHost`, `OrchestratorModal`, `KitPage`, `StoragePage`, `KanboardDrawer`): chunk chính giảm xuống `443 KB`.
- Tăng tốc deploy: bật `DOCKER_BUILDKIT=1`, nâng giới hạn build cache từ `8GB` lên `20GB` và chỉ prune layer cũ hơn `48h` (tránh tải/build lại các layer Chromium/CLI/Rust mỗi lần sửa UI).

## [0.10.0] — 20/12/2026
- Gọn khung chat theo thiết kế Orca (giai đoạn 1): thanh ngữ cảnh giữ 1 dòng (`Vai trò`, chip phiên CLI, worktree, `Ngữ cảnh`), đưa `Gắn phiên`, `Kanboard`, `Wrap-up` vào menu `⋯`.
- Gộp `CLI`, `Model`, `Effort` thành 1 viên duy nhất mở bảng chọn; thanh điều khiển tự xếp gọn khi màn hình hẹp.
- Banner `bwrap` chỉ hiện khi chọn `codex` ở chế độ Plan/Edit và có nút ẩn (lưu trình duyệt).
- Nút `Revert` và `Git` trên tin nhắn chỉ hiện khi di chuột, focus hoặc chạm; sửa chip nhánh trên topbar hiện đúng nhánh worktree và ưu tiên chỗ cho tiêu đề chat.

## [0.9.0] — 20/12/2026
- Mỗi chat làm được trên nhánh git riêng: tick "Làm trên nhánh riêng" ở màn chat mới của một dự án. Cascade tạo worktree ở `CASCADE_DATA_DIR/worktrees/<dự án>/<chat>` với nhánh `cascade/<tên-chat>-<mã>` tách từ nhánh đang checkout; CLI chạy trong worktree nên không đụng thư mục chính.
- Tệp git bỏ qua mà agent cần (luật riêng máy, `.ai/`, `memory/`, `.claude/…`, `node_modules`, `.env`, thêm đường dẫn trong `.worktreeinclude`) được nối symlink từ thư mục chính; báo cáo `.ai/` vẫn về một chỗ và cả ba CLI được ghi vào đó.
- Thanh ngữ cảnh hiện nhánh và nút "Gộp vào nhánh chính": fast-forward nếu được, không thì merge commit; xung đột thì hủy gộp và báo tệp để nhờ agent rebase. Thanh bên hiện tên nhánh dưới tên chat; tab Review có thêm phạm vi "Cả nhánh".
- Xóa chat gỡ worktree và nhánh; nhánh còn việc chưa commit hoặc chưa gộp thì hỏi lại trước. Xóa dự án gỡ worktree nhưng giữ nhánh. Chat tiếp nối (wrap-up) làm tiếp trên cùng worktree.

## [0.8.1] — 20/12/2026
- Sửa tab Review: các tệp trong diff bị ép dẹt thành vạch mỏng khi có nhiều tệp, không đọc được. Nay mỗi tệp giữ đủ chiều cao và khung tự cuộn.

## [0.8.0] — 20/12/2026
- Tab Review thành bộ xem diff có ghi chú (học cách làm của Orca, tự viết lại, không dùng mã của họ): chọn phạm vi "Lượt này" (từ lúc bắt đầu lượt gần nhất của chat, gồm cả commit trong lượt), "Chưa commit" (gồm tệp mới chưa add) hoặc "Commit gần nhất"; mỗi tệp có số dòng hai bên, thu gọn được.
- Di chuột vào dòng hiện nút **+**, kéo để chọn nhiều dòng rồi ghi chú. Nút "Gửi N ghi chú" gộp mọi ghi chú chưa gửi thành một tin ghi rõ tệp và dòng trong ô chat để xem lại trước khi gửi. Ghi chú lưu theo chat, đánh dấu Xong được, hiện lại khi diff đổi.
- API mới `GET /api/git/diff`; diff dài được cắt ở ranh giới tệp (400 KB), tệp mới quá lớn chỉ ghi tên.

## [0.7.6] — 20/12/2026
- Ảnh và tệp gửi kèm tin nhắn hiện lại trong lịch sử chat: ảnh thu nhỏ, bấm để phóng to; tệp khác là liên kết tải.
- Số chưa đọc trên tiêu đề tab chỉ đếm chat còn tồn tại (trước đây đếm cả chat đã xóa). Dự án thu gọn hiện số chat chưa đọc; đầu thanh bên có nút mở chat chưa đọc.

## [0.7.5] — 20/12/2026
- Model mới của agy hiện ra không cần tải lại trang: danh mục tự làm mới khi mở ô chọn model hoặc quay lại tab (nếu đã cũ hơn 2 phút). Máy chủ trả bản đang có ngay rồi làm mới ở nền sau 5 phút, và tải lại liền khi agy vừa được cập nhật.
- Chỉ ghép đuôi mức suy nghĩ (`-medium`…) khi model agy có biến thể đó; model không có biến thể được gửi nguyên tên, mức không có thì chọn mức gần nhất. Thêm nhãn "Rất cao", "Tối đa".
- Script deploy gắn đúng báo cáo của bản đang phát hành (trước đây có thể lấy báo cáo bản trước nếu nó nhắc tới bản sau).

## [0.7.4] — 19/12/2026
- Hội thoại agy, codex mới có tên đọc được: dòng đầu là `[dự án] tên chat` thay cho `[Cascade Context]`. Kho phiên hiện tên chat cho phiên agy không tên.
- Khối ngữ cảnh không còn lặp ở mọi lượt: agy, codex chỉ nhận khi mở phiên, khi nội dung đổi và mỗi 10 lượt; claude nhận qua `--append-system-prompt`, không nằm trong tin nhắn.
- Mã phiên được lưu ngay khi CLI trả về, nên khởi động lại hoặc đổi CLI giữa lượt không còn mở hội thoại thừa.
- Hội thoại agy đã bị xóa thì Cascade gỡ liên kết, mở hội thoại mới và báo trên khung chat.
- Chat đã wrap-up hiện thanh "Đã tiếp nối" kèm nút mở chat mới; chat tiếp nối đánh số `(phần 2)`, `(phần 3)`.

## [0.7.3] — 19/12/2026
- Sửa lỗi không xóa được hội thoại agy: Cascade đặt `--yes` sau mã hội thoại nên agy báo `conversation "--yes" not found`. Lỗi làm hỏng cả Kho phiên lẫn việc xóa thread, dự án.
- Xóa thread hoặc dự án mà còn phiên CLI chưa dọn được thì giao diện báo rõ phiên nào, thay vì im lặng.

## [0.7.2] — 18/12/2026
- Sửa test chống dùng lại mã TOTP (`tests/auth_flow.rs`) bị hỏng ngẫu nhiên khi chạy qua ranh giới bước 30 giây: test gửi lại đúng mã của bước đã dùng lúc setup thay vì tính lại theo giờ hiện tại. Thêm test thuần kiểm tra ranh giới bước, không phụ thuộc đồng hồ.
- Không đổi hành vi của ứng dụng.

## [0.7.1] — 18/12/2026
- Lời nhắc Cascade gắn mỗi lượt nói rõ: xong việc có sửa mã, phát hành, điều tra hoặc sự cố thì viết báo cáo `.ai/REPORT-<việc>.html` trước khi trả lời.
- Hết lượt, nếu agent đã commit mà không có tệp `.ai/*.html` nào mới, khung chat hiện thẻ **Chưa có báo cáo** với nút **Viết báo cáo**.
- `deploy_when_idle.py` cảnh báo khi phiên bản chưa có báo cáo HTML (không chặn), ghi một dòng vào memory dự án và kèm tình trạng báo cáo vào thẻ Kanboard.
- Khóa Stitch chuyển vào danh mục MCP, mã hóa bằng khóa chủ; tệp `stitch_config.json` cũ được chuyển tự động lần đầu đọc.
- Image cài sẵn Chromium: Playwright và Chrome DevTools dùng được ngay (chạy headless, `--no-sandbox`).

## [0.7.0] — 18/12/2026
- Cài đặt có tab **MCP**: danh sách MCP gợi ý (Context7, GitHub, Playwright, Chrome DevTools, Memory, SQLite chỉ đọc) để bật, tắt, chọn CLI dùng và nhập khóa. Bật toàn cục cho mọi dự án, áp dụng từ lượt chạy sau. Cascade context và Stitch hiện ở đầu danh sách như trước.
- Khóa mã hóa bằng khóa chủ, giao diện chỉ hiện 4 ký tự cuối. claude nhận MCP qua tệp `--mcp-config` tạm (quyền 600, xóa khi xong); codex qua `-c`, khóa đi bằng biến môi trường nên không nằm trong dòng lệnh; agy được đồng bộ bằng `agy mcp add/remove`, chỉ gỡ phần Cascade đã thêm.
- Nút **Kiểm tra** khởi động server, gọi `tools/list` và báo số tool hoặc lỗi (lỗi không lộ khóa).
- Playwright và Chrome DevTools cần trình duyệt trong container; image không cài sẵn để giữ nhẹ, thẻ ghi rõ lệnh cài.

## [0.6.2] — 18/12/2026
- Thẻ claude và codex trong hộp Quản lý CLI có mục **Dùng API key**. agy không có cách đăng nhập này.
- claude: Cascade giữ key đã mã hóa bằng khóa chủ (tệp quyền 600), chỉ đưa vào `ANTHROPIC_API_KEY` khi chạy claude và khi kiểm trạng thái; giao diện chỉ hiện 4 ký tự cuối. Gỡ key là quay lại gói đăng nhập.
- codex: key được đưa một lần qua stdin cho `codex login --with-api-key` để codex tự lưu; Cascade không giữ. Đang đăng nhập thì phải xác nhận; đang có lượt codex chạy hoặc đang đăng nhập bằng mã thiết bị thì từ chối. Lỗi trả về không lộ key.

## [0.6.1] — 18/12/2026
- **Terminal web** trong hộp Quản lý CLI để đăng nhập claude và agy ngay trên trình duyệt (kể cả qua Cloudflare Tunnel). Mặc định tắt; bật và mỗi lần mở đều cần mã TOTP. Bấm "Đăng nhập trong terminal web" trên thẻ claude hoặc agy thì một mã vừa bật vừa mở.
- Chế độ mặc định "Chỉ đăng nhập" là menu cố định (claude, agy, codex, xem trạng thái), không có shell. "Shell đầy đủ" phải bật riêng, cũng cần TOTP.
- Một phiên cùng lúc; tự đóng sau 10 phút không gõ, tối đa 30 phút, hoặc khi đăng xuất Cascade. Vé mở dùng một lần trong 60 giây, gắn với phiên đăng nhập; WebSocket kiểm Origin.
- Nhật ký ghi lúc mở, đóng, đổi cài đặt (giờ, IP, chế độ), không ghi nội dung gõ. `CASCADE_TERMINAL=off` khóa hẳn tính năng.
- `cascade-login -s` chỉ xem trạng thái, không đăng nhập.

## [0.6.0] — 18/12/2026
- Hộp **Quản lý CLI** trên thanh trên cùng (bấm vào chip hạn mức bất kỳ): cả 3 CLI trong một hộp với trạng thái đăng nhập, loại gói, hạn mức, phiên bản và nút cập nhật. Chip của CLI chưa đăng nhập có chấm đỏ.
- codex đăng nhập ngay trong hộp bằng mã thiết bị: Cascade hiện URL của OpenAI, mã một lần và thời gian còn lại. Đăng nhập lại phải xác nhận vì codex xoá phiên cũ ngay khi bắt đầu; đang có lượt codex chạy thì không cho bắt đầu.
- claude và agy đăng nhập trong terminal theo điều khoản của nhà cung cấp; hộp hiện sẵn lệnh để sao chép. Lệnh mới `cascade-login` đăng nhập lần lượt các CLI còn thiếu; bộ cài tự chạy nó ở cuối bước `install`.
- Chế độ Tự động bỏ qua CLI chưa đăng nhập; chọn tay một CLI chưa đăng nhập thì báo ngay thay vì gửi rồi lỗi.

## [0.5.5] — 18/12/2026
- Trang Nguồn kiến thức có khối "Thư viện kit" với ba thẻ Agent, Skill, Luật. Skill tìm được theo tên hoặc nội dung; skill có trong CATALOG mà thiếu SKILL.md thì hiện mờ.
- Bấm một mục thì đóng trang và mở tệp đó ở tab bên phải (trên điện thoại cũng đóng sidebar). Trang chỉ để xem.
- Tab bên phải đọc được tệp trong kit cả khi kit nằm ngoài workspace; tệp `credentials` luôn bị chặn.

## [0.5.4] — 18/12/2026
- Bản cài mới lấy kit từ `CASCADE_KIT_REPO` (URL git) ở lần chạy đầu; kit nằm trong thư mục con của repo thì đặt thêm `CASCADE_KIT_SUBDIR`. Clone lỗi thì dùng kit mẫu, Cascade vẫn chạy.
- Kit mẫu đi kèm giờ được tạo thành repo git trên máy, nên trang Nguồn kiến thức mở được và commit được phần sửa. Kit không có remote thì trang không kiểm GitHub, nút đổi thành "Commit trên máy".
- Test chặn email, IP và đường dẫn của một máy cụ thể trong kit mẫu. Kit đã có thì không bị đụng tới; trên NAS không có gì đổi.

## [0.5.3] — 18/12/2026
- Mã Cascade đã ở `Workspace/cascade/app`, hiện ở khối "Hệ thống".
- Trang Nguồn kiến thức có mục "Luật trong các dự án": so từng dự án với kit, liệt kê tệp luật cũ (`.agents/`, `.claude/`, `.codex/`, `.mcp.json`) và nút "Đồng bộ dự án". Cascade gọi tool của chính kit, không đụng `AGENTS.md` riêng của dự án.
- Bấm Cập nhật xong thì tự đồng bộ luật xuống mọi dự án, nên CLI dùng luật mới ngay ở lượt sau (trước đây các dự án khác vẫn giữ luật cũ, ví dụ viết kế hoạch bằng Markdown thay vì HTML).

## [0.5.2] — 18/12/2026
- Chuẩn bị dời mã Cascade sang `Workspace/cascade/app` (chưa dời). Khi có thư mục này, Cascade hiện nó ở khối "Hệ thống" trên sidebar, không cho xoá, và bỏ qua liên kết tên cũ để không thành hai dự án trùng nhau.
- Script `scripts/move_app.py`: in kế hoạch, dời lúc không có lượt chat (kèm đổi tên thư mục phiên Claude, sửa project agy và đường dẫn trong cơ sở dữ liệu, có sao lưu), và lùi lại theo nhật ký.
- Script deploy tự tìm đường dẫn của mã và kit, không còn ghi cứng.

## [0.5.1] — 18/12/2026
- Nguồn kiến thức: được commit `memory/USER.md` (giờ chỉ còn quy tắc PO, là một phần bộ não); thay vào đó chặn `memory/HOST.md`, tệp cấu hình máy chỉ có trên máy.

## [0.5.0] — 18/12/2026
- Trang mới "Nguồn kiến thức" (nút sách ở chân sidebar): xem repo chứa luật, skill, mẫu, tool dùng chung (trên NAS là HomeNas), số commit mới trên GitHub và các tệp sẽ đổi. Bấm Cập nhật để lấy về; Cascade chỉ cập nhật kiểu fast-forward, từ chối khi hai bên đã rẽ nhánh hoặc khi tệp đang sửa trên máy cũng sắp bị đổi.
- Cùng trang: commit và đẩy lên các tệp đã sửa trong kit. Tệp ngoài kit không bị đụng tới; khoá git, `.env` và `memory/USER.md` bị chặn.
- Trên NAS, Cascade đọc kit qua `Workspace/cascade/kit` (liên kết tới `HomeNas/shared`), bước đầu của cấu trúc mới. Không dời tệp hay dự án nào.

## Cũ hơn
- Bản 0.4: `docs/changelog-0.4.md`.
- Bản 0.3 trở về trước: `docs/changelog-0.3.md`.
