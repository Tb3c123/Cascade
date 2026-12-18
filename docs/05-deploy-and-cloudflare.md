# Triển khai Cascade và vận hành Cloudflare

> Tài liệu này dành cho NAS chạy CasaOS, nên dùng đường dẫn của máy đó. Máy khác xem mục Cài đặt trong `README.md`.

## 1. Chuẩn bị trên HomeNas

Chạy các lệnh dưới đây trên host có Docker và CasaOS khi đến lịch triển khai.
Track này chỉ tạo và kiểm tra tệp; không build hoặc khởi động container.
Kiểm tra cổng 8098 còn trống bằng `ss -ltn 'sport = :8098'` trên host.
Tạo `/DATA/AppData/cascade` và kiểm tra các đường dẫn mount trong hai Compose.
Không mount `/DATA/AppData/claude-cli/claude.json` vào `/root/.claude.json` nếu trên host
đường dẫn đó là thư mục rỗng; `claude` lưu OAuth chính tại `/root/.claude/.credentials.json`.

Các thư mục xác thực được giữ trên host: `antigravity-cli/gemini`, `claude-cli`,
`codex-cli` dưới `/DATA/AppData`. `antigravity-cli/local-bin` được mount chỉ đọc.
`agy` phải có sẵn ở đó, chạy được cùng các phụ thuộc trong Debian Bookworm.
Container dùng `SYS_ADMIN` cùng `apparmor/seccomp/systempaths=unconfined` cho `bwrap`; không mount Docker socket.

## 2. Build và đăng ký CasaOS Native

`docker build` tạo image; `casaos-compose.yml` đăng ký ứng dụng Native.
Không chạy `docker compose up -d`: thao tác này tạo CasaOS Legacy App.

```bash
cd <Workspace>/cascade/app   # trước khi dời: <Workspace>/Cascade
docker compose -f casaos-compose.yml config --quiet
docker build -t cascade-app:latest .
python3 <Workspace>/cascade/kit/tools/project_loader/casaos_apply.py \
  --app cascade \
  --file "$PWD/casaos-compose.yml" --wait 10
```

Thường chỉ cần `python3 scripts/deploy_when_idle.py`: script tự tìm đường dẫn, build rồi chờ rảnh mới apply.
Dời mã Cascade sang `cascade/app`: `python3 scripts/move_app.py` (in kế hoạch), `--apply`, lùi bằng `--rollback`.
Host Keeper xử lý yêu cầu; helper thử apply và chuyển sang install nếu gặp 404.
Nếu nhận `QUEUED_FOR_HOST_KEEPER`, chờ kết quả trước khi coi là triển khai thành công.
Nếu Keeper không hoạt động, nhập `casaos-compose.yml` bằng CasaOS Web UI →
“Install a customized app” → Import. Giữ nguyên metadata và image local đã build.

Kiểm tra tile Cascade là Native App, icon `/icon.svg`, cổng 8098 và health:

```bash
curl -fsS http://127.0.0.1:8098/api/health
docker inspect --format '{{.State.Health.Status}}' cascade
docker logs --tail 50 cascade
```

Mở `http://<IP-HomeNas>:8098`, hoàn tất tài khoản/2FA và kiểm tra cả ba CLI.
Nếu sandbox lỗi, kiểm tra user namespaces/AppArmor trên host; không tắt sandbox Codex.

## 3. Sao lưu và khôi phục SQLite

Sao lưu toàn bộ `/DATA/AppData/cascade`, gồm `cascade.db`, `.master_key`,
attachments và các tệp WAL/SHM còn tồn tại. Khóa phải đi cùng đúng bản dữ liệu:
mất hoặc thay `.master_key` sẽ khiến bí mật TOTP đã mã hóa không giải mã được.
Nếu tự cấu hình `CASCADE_MASTER_KEY`, bảo quản riêng đúng giá trị đó.

Đợi hết lượt CLI, dừng **chỉ Cascade** trong CasaOS và xác nhận đã dừng.
Không sao chép riêng DB đang chạy: các giao dịch mới có thể còn trong WAL.
Với ứng dụng đã dừng, chạy trên host bằng quyền đọc được dữ liệu:

```bash
umask 077
mkdir -p /mnt/disk2/Backups/cascade
backup_file="/mnt/disk2/Backups/cascade/cascade-$(date -u +%Y%m%dT%H%M%SZ).tar.gz"
tar -czf "$backup_file" -C /DATA/AppData cascade
tar -tzf "$backup_file"
sha256sum "$backup_file"
```

Khởi động lại Cascade qua CasaOS sau khi sao lưu thành công.
Giữ bản sao ở nơi hạn chế truy cập và mã hóa bản sao khi chuyển ra ngoài máy.
Sao lưu riêng các thư mục CLI nếu cần phục hồi đăng nhập; không đưa token vào Git/log.

Khôi phục: kiểm tra checksum, dừng Cascade, rồi đổi tên thư mục dữ liệu hiện tại
thành một bản dự phòng có timestamp. Không trộn DB/WAL/SHM cũ với bản phục hồi.
Giải nén archive tin cậy vào `/DATA/AppData` bằng `tar -xzpf <archive> -C /DATA/AppData`.
Giữ quyền sở hữu, đặt `.master_key` quyền 600 và kiểm tra SQLite bằng
`sqlite3 /DATA/AppData/cascade/cascade.db 'PRAGMA integrity_check;'` trên host có sqlite3.
Khởi động qua CasaOS, kiểm tra health, đăng nhập/2FA và attachments trước khi xóa bản dự phòng.

## 4. Cloudflare Tunnel và Zero Trust Access

Dùng domain đã quản lý trên Cloudflare. Trước khi công bố hostname, tạo Access
application loại Self-hosted cho toàn bộ `chat.example.com` (mọi đường dẫn).
Bật phương thức đăng nhập One-time PIN (Email OTP), chọn cho application;
tạo policy Allow với Include → Emails là danh sách email cụ thể được phép.
Không dùng Everyone hoặc Bypass; giữ đăng nhập/2FA Cascade sau lớp Access.
Xem [hướng dẫn Email OTP](https://developers.cloudflare.com/cloudflare-one/integrations/identity-providers/one-time-pin/).

Tạo named Cloudflare Tunnel và cài connector `cloudflared` trên host HomeNas.
Thêm published application route: hostname `chat.example.com`, service HTTP,
URL `http://127.0.0.1:8098`. Cloudflare nhận HTTPS và chuyển đến origin HTTP.
Địa chỉ loopback này yêu cầu connector chạy trên host hoặc dùng host network;
connector trong container bridge riêng không truy cập Cascade bằng loopback đó.
Xem [cấu hình Tunnel](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/get-started/create-remote-tunnel/).

Đổi `CASCADE_COOKIE_SECURE: "true"` trong **cả hai** Compose rồi apply lại Native
bằng helper ở mục 2. Cấu hình tương đương biến môi trường `CASCADE_COOKIE_SECURE="true"`.
Sau đó dùng HTTPS để đăng nhập; truy cập HTTP qua IP LAN không gửi cookie Secure.
Không mở cổng router 8098 ra Internet. Lưu ý mapping mặc định lắng nghe mọi interface;
giới hạn LAN bằng firewall host nếu cần tránh đường truy cập bỏ qua Access.
Không cache HTML/API/SSE của Cascade; đặt Cache Rule bypass cho hostname ứng dụng.
Thử cửa sổ riêng tư: yêu cầu OTP trước khi thấy Cascade, email ngoài danh sách bị chặn,
cookie có Secure và lượt chat SSE chạy liên tục. Giữ token Tunnel ngoài Git và log.

## 5. Nâng cấp CLI và quay lui

Claude/Codex được cài từ gói chính chủ khi build image. Để nâng cấp, sao lưu dữ liệu,
đợi hết lượt CLI, lưu image đang dùng rồi build lại runtime với cache mới:

```bash
docker image tag cascade-app:latest cascade-app:rollback
docker compose build --no-cache
```

Apply lại bằng helper mục 2 và kiểm tra `claude --version`, `codex --version`,
`agy --version` qua terminal ứng dụng CasaOS; thử một lượt chat cho từng CLI.
Không dùng `npm update` trong container đang chạy vì thay đổi mất khi tạo lại container.
Nâng cấp `agy` bằng quy trình chính chủ trên host quản lý `antigravity-cli/local-bin`;
Cascade chỉ đọc mount đó. Giữ bản binary cũ để có thể quay lui riêng `agy`.
Không xóa hoặc ghi đè `/DATA/AppData/*`; các mount giữ nguyên xác thực và dữ liệu.
Các gói npm không ghim phiên bản nên ghi lại phiên bản sau mỗi lần build.
Nếu lỗi, đổi image trong cả hai Compose sang `cascade-app:rollback`, apply lại.
Nếu có đổi schema DB, khôi phục cả dữ liệu và khóa tương ứng trước khi chạy image cũ.
