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
```bash
./install/cascade.sh login agy      # mở URL, dán mã xác thực
./install/cascade.sh login claude
./install/cascade.sh login codex    # nhập mã thiết bị trên trình duyệt
./install/cascade.sh status
```
Đăng nhập nằm trong volume `cascade-home`, cập nhật không mất. Đừng chép token giữa các máy.

## Dữ liệu
| Thứ | Nơi lưu |
|---|---|
| Workspace (HomeNas, shared) | thư mục `workspace/` hoặc `CASCADE_WORKSPACE` |
| Hội thoại, khóa mã hóa | volume `cascade-data` |
| Đăng nhập CLI | volume `cascade-home` |

`docker compose down -v` xóa cả hai volume.

## Tùy chọn
- `CASCADE_PORT` đổi cổng (mặc định 8098).
- `CASCADE_BIND=0.0.0.0` cho máy khác trong mạng truy cập. Kết nối là HTTP không mã hóa, và CLI chạy được lệnh trong container, nên chỉ bật trong mạng bạn tin cậy.
- Lệnh khác: `start`, `stop`, `update`, `logs`.

## Giới hạn
- Chế độ Plan và Edit của `codex` cần sandbox `bwrap`, bản cài này không bật; dùng Auto.
- Đã thử trên Linux x86_64. Windows, macOS và ARM chưa được thử trên máy thật.
- Cấu hình cho NAS (CasaOS) nằm ở `casaos-compose.yml`.
