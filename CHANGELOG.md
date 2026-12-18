# Changelog — Cascade

Mỗi phiên bản phải có một mục ở đây trước khi deploy. Giờ ghi theo giờ Việt Nam.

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

## [0.4.21] — 18/12/2026
- Trang dọn hội thoại: phiên CLI do Cascade tạo mà không còn gắn với hội thoại nào (sót lại sau "Tiếp nối", Revert hoặc xóa hội thoại) không còn bị tự ghim, tích chọn và xóa được ngay. Phiên "Lead" tạo ngoài Cascade vẫn được ghim như cũ.
- Xóa hội thoại hoặc dự án dọn luôn các phiên CLI cũ của hội thoại đó, không chỉ phiên đang gắn. Phiên đã chuyển sang hội thoại khác được giữ.
- Hội thoại thuộc dự án được nhắc ghi kế hoạch và báo cáo thành HTML trong `.ai/` rồi chỉ tóm tắt trong chat; câu hỏi thường vẫn trả lời bằng chữ.

## [0.4.20] — 17/12/2026
- Sidebar chia hai khối: "Dự án" ở trên, "Hội thoại" (không thuộc dự án nào) ở dưới, thay cho nhóm "Tự do". Mỗi khối cuộn riêng nên "Hội thoại" luôn còn thấy khi có nhiều dự án.
- Đầu sidebar có dòng phụ và số phiên bản; nút "Cuộc trò chuyện mới" tô màu chính; dự án đang chọn có viền. Bảng màu giữ nguyên.
- Đóng gói phông Inter và JetBrains Mono (đủ dấu tiếng Việt), máy nào cũng hiện giống nhau và không tải từ mạng ngoài.

## [0.4.19] — 17/12/2026
- Sidebar: mỗi dự án chỉ còn một nút, mặc định là số hội thoại; bấm mở menu "Cuộc trò chuyện mới" và "Xóa dự án" (trước đây là số, nút + và nút × đứng cạnh nhau).
- Sửa lỗi danh sách dự án dài đẩy "Chủ Workspace" và ô nhập chat ra khỏi màn hình; nay chỉ danh sách dự án cuộn.
- Bỏ mục "Tài liệu" ở chân sidebar.

## [0.4.18] — 17/12/2026
- Tab Design hiện cả màn hình Stitch vừa sinh: danh sách của Stitch có lúc trễ, nên Cascade bù bằng các màn hình được nhắc trong chat, kể cả khi danh sách không rỗng.

## [0.4.17] — 17/12/2026
- Thanh trên cùng hiện nhánh Git của dự án; tự đọc lại khi một lượt chạy bắt đầu hoặc kết thúc và khi quay lại cửa sổ. Chỗ hẹp thì tự ẩn để nhường tiêu đề.
- Artifacts hiện giờ sửa gần nhất; Plan, Report và tệp trong `.ai/artifacts` có trạng thái "Đang viết", "Đã xong" hoặc "Đang xem".
- Cột phải tự cập nhật khi lượt chạy kết thúc, không phải đóng rồi mở lại.
- Bấm tệp trong `.ai/artifacts` mở đúng tệp đó (trước đây mở nhầm tab Design trống).

## [0.4.16] — 17/12/2026
- Nhật ký công cụ hiện thời gian chạy thật của từng lệnh và tổng thời gian (trước đây luôn ghi "0,1 giây"); công cụ của `claude` có dấu ✓ hoặc × khi chạy xong.
- Khối code hiện tên tệp khi CLI có ghi (```` ```ts:src/a.ts ````, `title="…"` hoặc chú thích ở dòng đầu).
- Sidebar: số hội thoại và chấm đang chạy ở từng dự án, gợi ý phím Ctrl K / ⌘K trong ô tìm, mục "Tài liệu" ở chân.
- Sửa nền xám của nút "Gắn phiên có sẵn" và "Kanboard", và liên kết "Stitch ↗" bị gạch chân tím.

## [0.4.15] — 17/12/2026
- Design: workspace chưa gắn Stitch thì Cascade tự gắn, theo thứ tự ID trong chat, dự án trùng tên workspace (chỉ khi có đúng một), rồi dự án agent vừa tạo bằng `create_project`. Không rõ thì để bạn chọn.
- Chọn dự án Stitch trong danh sách là gắn ngay; bỏ nút "Gắn". Dự án đang gắn có nhãn cho biết đã tự gắn bằng cách nào, kèm nút "Đổi project".
- Đổi dự án Stitch thì nút "Stitch ↗" mở đúng dự án mới, không còn giữ liên kết cũ.

## [0.4.14] — 17/12/2026
- Giao diện tối chuyển từ đen thuần sang tông obsidian/slate dễ nhìn hơn; cập nhật `DESIGN.md` theo.
- Trang chủ mới (Dashboard): hạn mức 3 CLI, lưới dự án chọn nhanh và hàng tác vụ nhanh đưa thẳng vào thanh chat.
- Nút Revert trên tin nhắn của bạn mờ đi và chỉ rõ khi rê chuột hoặc focus (luôn rõ trên màn cảm ứng).
- Cột phải: Artifacts chia nhóm Plan / Report / Design / Docs; tệp HTML/Markdown có nút Toàn màn hình.

## [0.4.13] — 17/12/2026
- Tab Design hiện đủ màn hình Stitch: khi `list_screens` của Stitch trả rỗng, Cascade dò mã màn hình được nhắc trong chat của dự án, hỏi Stitch từng màn hình và nhớ lại những mã còn dùng được.

## [0.4.12] — 17/12/2026
- Stitch: ảnh màn hình tải qua công cụ `download_file` của Stitch MCP (`/api/stitch/file`) vì URL ảnh gốc đòi đăng nhập Google nên trước đó hiện ô lỗi.

## [0.4.11] — 17/12/2026
- Revert: một nút duy nhất trên tin nhắn của bạn, bấm được cả khi CLI đang nghĩ. Nó dừng CLI ngay, xóa từ tin nhắn đó trở đi và đưa nguyên văn đoạn chat về thanh nhập để sửa rồi gửi lại. Bỏ nút Sửa vì trùng việc.
- Máy chủ chờ CLI dừng hẳn rồi mới xóa tin nhắn, nên CLI không thể ghi đè lên phần vừa revert.
- Chat chỉ tự cuộn xuống đáy khi bạn đang ở gần đáy hoặc vừa gửi tin; cuộn lên đọc thì có nút "Xuống cuối". Thông báo cập nhật CLI dời lên góc trên, không đè nút Gửi.
- Stitch: chọn dự án từ danh sách không còn gắn ID dạng `projects/…` làm tab Design trống; dự án chưa có màn hình thì hiện ảnh đại diện; ảnh Stitch được máy chủ tải hộ qua `/api/stitch/asset` (chỉ host Google cho phép, khóa API không gửi sang host ảnh).

## [0.4.10] — 17/12/2026
- Cột phải chỉ tự mở báo cáo `.ai/*.html` được tạo hoặc sửa trong chính lượt vừa xong. Nhắc tên tệp cũ không còn làm nó bật lên; nhắc nhiều tệp thì mở tệp mới nhất.
- Báo cáo đang mở mà bị ghi đè thì tab tải lại nội dung mới, không giữ bản cũ.

## [0.4.9] — 17/12/2026
- `codex` ở chế độ Edit dùng được Git: mở mạng và cho ghi `.git` của dự án, cả khi tiếp tục phiên cũ. Thư mục ngoài dự án vẫn bị khóa.
- Cả ba CLI nhận cùng thư mục ngữ cảnh (`shared` và workspace), cùng biến `CASCADE_WORKSPACE_ROOT`, `CASCADE_SHARED_DIR`, và cùng cấu hình Git từ `shared/git/gitconfig` nếu có.
- `codex` kết nối Stitch kèm khóa, lấy từ biến môi trường.
- Kéo rộng cột phải không còn làm vỡ khung chat: khung chat luôn rộng ít nhất 360px, thanh hạn mức tự rút gọn thay vì đè lên tab, và kéo qua vùng xem HTML không bị kẹt.
- Mở cột phải trên màn hình nhỏ không còn bóp hẹp khung chat.

## [0.4.8] — 17/12/2026
- Bỏ giá trị mặc định của NAS: không đặt biến môi trường thì dữ liệu nằm ở `~/.cascade`, workspace ở `~/Cascade-workspace`; image dùng `/data` và `/workspace`. `casaos-compose.yml` ghi rõ đường dẫn NAS.
- Mở repo bằng Claude Code trên máy khác không còn bị hook chặn lệnh: hook tự bỏ qua khi máy không có `pre_tool_guard.py`.
- `AGENTS.md` dùng chung được; quy trình, ghi nhớ và cấu hình agent của từng máy tách ra tệp không commit.
- `docker compose up -d` ở gốc repo giờ chạy bản cài chung thay vì cấu hình NAS.

## [0.4.7] — 17/12/2026
- Tab phải xem được tệp `.html`: hiển thị trong khung `iframe` cô lập (`sandbox="allow-scripts"`), có nút chuyển sang mã nguồn.
- Tự mở tab phải khi lượt trả lời vừa xong có nhắc `.ai/*.html`; bấm liên kết `.html` trong chat cũng mở được.
- Mục Artifacts ở Tổng quan thêm `.ai/PLAN.html`, `.ai/REPORT.html` và `.ai/artifacts/`.
- Quy ước chung (HomeNas): Plan/Report mặc định xuất HTML artifact thay cho Markdown.

## [0.4.6] — 17/12/2026
- Tạo và xoá Project (workspace) ngay trên thanh bên; Cascade tạo/xoá luôn project tương ứng của `agy` (1:1). Xoá Project mặc định giữ mã nguồn trên đĩa.
- Xoá Thread xoá luôn phiên CLI gốc do Cascade tạo (agy, claude, codex); phiên nhập từ ngoài chỉ xoá khi chọn rõ. Kết quả dọn dẹp trả về trong `cleanup`.
- Thêm kiểm thử tạo/xoá workspace và thread 1:1.

## [0.4.5] — 17/12/2026
- Hội thoại mới của `agy` vào đúng project của workspace thay vì `CLI Project` chung: Cascade truyền `--project` cho phiên mới.
- Tìm project `agy` theo thư mục workspace; chưa có thì tự tạo tệp project (dùng được trên bản cài mới). Lỗi ghi tệp thì bỏ qua, chat vẫn chạy.
- Phiên đang chạy (resume `-r`), phiên tạm và chat tự do giữ nguyên. `claude` và `codex` không đổi.

## [0.4.4] — 17/12/2026
- Mở tab Screens của workspace chưa gắn Stitch: nếu chat của workspace có link hoặc ID dự án Stitch thì tự gắn và hiện màn hình, không cần bấm Gắn.

## [0.4.3] — 17/12/2026
- Tab Screens hiện ảnh các màn hình từ Stitch Project đã gắn: trước đây Stitch trả ảnh dạng đối tượng nên thẻ chỉ ghi "Stitch Screen" và xem trước trống.

## [0.4.2] — 17/12/2026
- Chuỗi hỏi–đáp (thẻ câu hỏi, câu trả lời, phần AI tiếp theo) của cùng một CLI nằm trong một khung trả lời, không tách thành nhiều tin nhỏ.
- Lệnh `/` trong ô nhập và trong tin đã gửi được tô nền theo màu CLI; đổi CLI thì màu đổi, lệnh CLI đó không có thì không tô.
- Tách mã chat và ô nhập thành thư mục con `reply/` và `slash/`.

## [0.4.1] — 17/12/2026
- Bản cài mới có bố cục giống `/mnt/disk1/Workspace`: workspace `Main` (vai trò Main, Assistant, Dev Lead) và `shared/` đầy đủ.
- `shared/` gồm `dev_skills/` (kèm `CATALOG.md`), `templates/` quy tắc làm việc và `memory/USER.md`; đã bỏ chi tiết riêng của NAS.
- Chat đầu tiên đổi tên thành `Main`; bản đã cài không bị ghi đè.

## [0.4.0] — 16/12/2026
- Bộ cài cho máy bất kỳ: `install/cascade.sh` (Linux, macOS) và `cascade.ps1` (Windows), dùng Docker.
- Image có sẵn cả `agy`, `claude`, `codex`; đăng nhập lưu trong volume riêng.
- Bản cài mới có workspace mẫu HomeNas Operations và chat `[HomeNas] Main` giới thiệu hệ thống.
- Cập nhật `agy` và `codex` không còn đòi container của NAS hay Docker.
- Tự build image x86 và ARM khi gắn tag phiên bản.

## Cũ hơn
- Bản 0.3 trở về trước: `docs/changelog-0.3.md`.
