# Changelog — Cascade 0.11

## [0.11.1] — 21/12/2026
- Gộp tab **Vai trò** (`RoleRouteEditor`) vào mục thu gọn *“Nâng cao: Định tuyến theo vai trò (chỉ chạy khi CLI = Auto)”* trong tab **Điều phối & Ngữ cảnh**; menu Cài đặt gọn còn **5 mục**.
- Tab **Tầng Model**: rút gọn nhãn model trong `<select>` (bỏ hậu tố `(Alias)`… khỏi bị cắt), cân đều chiều cao 3 cột `agy | claude | codex`, và thêm dòng giải thích khi nào bảng được dùng.

## [0.11.0] — 20/12/2026
- Nâng cấp UI Cài đặt sang dạng **Dashboard 2 cột** (rộng `1000px`, cao `88vh`, mobile toàn màn hình `100dvh`): thêm menu dọc bên trái có chấm trạng thái, header & footer cố định có chỉ báo *“Có thay đổi chưa lưu”* và nút **Hoàn tác**.
- Thêm tab **Tổng quan** (mặc định khi mở Cài đặt) với 4 thẻ KPI bấm nhảy thẳng sang mục tương ứng và bảng tổng tiêu hao usage theo CLI.
- Mục **Tầng Model** đổi sang **lưới 3 cột ngang (`agy | claude | codex`)** dễ so sánh, kèm badge usage ở đầu mỗi cột và **bảng chi tiết usage theo CLI & Model** có lọc nhanh.
- Backend bổ sung cột `model` trong `cli_usage_events` (tương thích ngược với 296 bản ghi cũ) và endpoint mới `GET /api/quota/usage`.
