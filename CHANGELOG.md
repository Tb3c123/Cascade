# Changelog — Cascade

Mỗi phiên bản phải có một mục ở đây trước khi deploy. Giờ ghi theo giờ Việt Nam.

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

## [0.3.7] — 16/12/2026
- Nút đang chờ kết quả có vòng xoay: gửi, dừng, đính kèm, sửa lại và revert tin nhắn, Wrap-up (kể cả nút trong dải cảnh báo).
- Nút Gửi giữ vòng xoay tới khi máy chủ nhận tin, rồi mới hiện nút Dừng.
- Cập nhật, lùi bản và kiểm tra lại CLI xoay đúng nút đang chạy; đóng bảng rồi mở lại vẫn thấy.
- Kanboard, cài đặt, hạn mức, đăng nhập, đăng xuất, gắn phiên, gắn Stitch, quản lý và xóa hội thoại cũng vậy.
- Gắn Stitch lỗi thì báo lỗi; kiểm tra bản mới xong thì báo kết quả.

## [0.3.6] — 16/12/2026
- Wrap-up: CLI đang làm việc tự viết prompt bàn giao ngay trong chat, rồi điền sẵn vào ô nhập của chat mới.
- Wrap-up không còn ghi đè `context.md` của dự án; ghi chú bàn giao đi theo sang chat mới.
- Bỏ lượt tóm tắt ngầm chờ tối đa 12 giây; lỗi hoặc hết quota thì ghép ngay bản dự phòng.
- Tóm tắt của chat trước không còn bị chèn lại ở nhiều lượt.

## [0.3.5] — 16/12/2026
- Wrap-up hiện vòng xoay và trạng thái; bấm dồn hoặc bấm từ nhiều tab chỉ ra một chat mới.
- Sửa `claude` Turbo và `codex` Edit thoát lỗi ngay khi chạy.
- Ghi rõ dưới ô nhập: chế độ đang chọn cho phép CLI làm gì.

## [0.3.4] — 16/12/2026
- `codex` ở Auto có toàn quyền như `agy` và `claude`: hết bị chặn Docker, mạng và ghi tệp.
- Kiểm tra quyền này sau mỗi lần deploy và cập nhật CLI; hỏng thì ghi LỖI vào log và Kanboard.
- Chú thích chế độ ghi rõ quyền của `codex`.

## [0.3.3] — 16/12/2026
- Sửa không đổi được trạng thái, không sửa được và không bình luận được task Kanboard trong Cascade.
- Báo lỗi khi Kanboard từ chối thao tác; đổi địa chỉ Kanboard phải nhập lại token.
- Deploy dừng khi apply thất bại; thêm cột Cancel cho bảng Kanboard của dự án.

## [0.3.2] — 16/12/2026
- Giờ đặt lại hạn mức của cả 3 CLI hiển thị theo giờ Việt Nam.
- Nhật ký deploy ghi giờ Việt Nam.
- Deploy bắt buộc có mục CHANGELOG và tự ghi thẻ Kanboard sau khi chạy thành công.

## [0.3.1] — 16/12/2026
- Bấm vào tên tệp trong chat để xem, mở đúng dòng khi ghi `tệp:dòng`.
- Tệp `.md` hiện bản đã định dạng; có thẻ tệp cuối câu trả lời.
- Tìm tệp theo tên, gồm cả thư mục `.ai`; không đi theo liên kết tượng trưng.

## [0.3.0] — 16/12/2026
- Báo CLI có bản mới; nút cập nhật và lùi bản cho từng CLI.
- Một kho CLI chung cho mọi container (claude 2.1.348, codex 0.178.0).
- Sửa `codex` không tiếp tục được hội thoại cũ và lấy sai mã phiên.
- Danh sách hội thoại `agy` không còn bị giới hạn.

## [0.2.2] — 16/12/2026
- Xem trước 4 lượt mới nhất trước khi xoá hội thoại.
- Lượt chat bị ngắt khi khởi động lại được đánh dấu lỗi; deploy chờ lúc rảnh.

## [0.2.1 trở về trước]
- Trang quản lý lịch sử và dung lượng CLI; chi tiết hạn mức theo từng CLI.
- Sửa thẻ câu hỏi bị trống; hiện số phiên bản trên giao diện.
- Đổi tên dự án OmniChat thành Cascade.
