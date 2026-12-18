# Cascade

Một giao diện web chung cho ba CLI chính thức: `agy` (Antigravity), `claude` và `codex`.

## Cài đặt
Cần [Docker](https://docs.docker.com/get-docker/) (Windows, macOS dùng Docker Desktop) và Git.

```bash
git clone https://github.com/Tb3c123/Cascade.git && cd Cascade
./install/cascade.sh install        # Windows: .\install\cascade.ps1 install
```

Mở http://localhost:8098, đặt mật khẩu và quét mã xác thực hai bước **ngay** (ai mở trang đầu tiên sẽ là chủ).

## Đăng nhập CLI (mỗi máy một lần)
Bước `install` tự chạy `cascade-login` ở cuối: lệnh này đăng nhập lần lượt các CLI còn thiếu bằng luồng chính chủ của từng CLI. Làm lại về sau:
```bash
./install/cascade.sh login           # các CLI còn thiếu
./install/cascade.sh login claude    # đăng nhập lại một CLI
```
Trong terminal bên trong container (vd console của Docker Desktop): `cascade-login`.

Trên web, bấm vào chip hạn mức trên thanh trên cùng để mở hộp **Quản lý CLI**: xem CLI nào đã đăng nhập, hạn mức, phiên bản. codex đăng nhập ngay trong hộp bằng mã thiết bị (cần bật đăng nhập bằng mã thiết bị trong cài đặt bảo mật ChatGPT; đăng nhập lại sẽ đăng xuất phiên cũ ngay). claude và agy đăng nhập trong terminal, vì điều khoản của nhà cung cấp không cho ứng dụng khác trung chuyển mã đăng nhập; Cascade chỉ đọc trạng thái. Chế độ Tự động bỏ qua CLI chưa đăng nhập.

claude và agy cũng đăng nhập được ngay trên web bằng **terminal web** ở cuối hộp: mặc định tắt, bật và mỗi lần mở cần mã TOTP. Chế độ "Chỉ đăng nhập" chỉ có menu đăng nhập, không có shell; "Shell đầy đủ" phải bật riêng. Một phiên cùng lúc, tự đóng sau 10 phút không gõ hoặc 30 phút. Muốn khóa hẳn: đặt `CASCADE_TERMINAL=off`.

Không dùng gói đăng nhập? Mở "Dùng API key" trên thẻ claude hoặc codex (tính tiền theo API). Key của claude được Cascade giữ mã hóa; key của codex được đưa cho codex tự lưu.

Đăng nhập nằm trong volume `cascade-home`, cập nhật không mất. Đừng chép token giữa các máy.

## MCP
Cài đặt › MCP: bật các MCP gợi ý cho từng CLI, nhập khóa nếu cần và bấm **Kiểm tra** để xem server chạy được không. Khóa được mã hóa; với agy, Cascade thêm vào cấu hình MCP của chính agy bằng `agy mcp add`. Image có sẵn Chromium nên Playwright và Chrome DevTools chạy được ngay. Khóa Stitch cũng nằm trong danh mục này.

Khi agent commit mà không viết báo cáo `.ai/REPORT-<việc>.html`, khung chat hiện thẻ **Chưa có báo cáo** để nhắc.

## Dữ liệu
| Thứ | Nơi lưu |
|---|---|
| Workspace (Main, shared) | thư mục `workspace/` hoặc `CASCADE_WORKSPACE` |
| Hội thoại, khóa mã hóa | volume `cascade-data` |
| Đăng nhập CLI | volume `cascade-home` |

`docker compose down -v` xóa cả hai volume.

## Tùy chọn
- `CASCADE_PORT` đổi cổng (mặc định 8098).
- `CASCADE_BIND=0.0.0.0` cho máy khác trong mạng truy cập. Kết nối là HTTP không mã hóa, và CLI chạy được lệnh trong container, nên chỉ bật trong mạng bạn tin cậy.
- Lệnh khác: `start`, `stop`, `update`, `logs`.

## Kit kiến thức
Kit là thư mục `workspace/shared`: luật nhóm, skill, mẫu dùng chung cho mọi dự án. Lần chạy đầu, nếu chưa có kit:
- Có `CASCADE_KIT_REPO` (URL git): Cascade clone repo đó. Kit nằm trong thư mục con của repo thì đặt thêm `CASCADE_KIT_SUBDIR` (vd `shared`).
- Không đặt, hoặc clone lỗi: Cascade chép kit mẫu đi kèm và tạo repo git trên máy để bạn commit phần sửa.

Trang Nguồn kiến thức cập nhật kit bằng `git pull --ff-only` và đẩy phần sửa lên. Repo riêng tư thì cấu hình đăng nhập git trong container; Cascade không lưu token. Kit đã có thì không bị đụng tới; muốn đổi nguồn, xoá `workspace/shared` rồi khởi động lại.

## Giới hạn
- Chế độ Plan và Edit của `codex` cần sandbox `bwrap`, bản cài này không bật; dùng Auto.
- Đã thử trên Linux x86_64. Windows, macOS và ARM chưa được thử trên máy thật.
- Cấu hình cho NAS (CasaOS) nằm ở `casaos-compose.yml`.
