<div align="center">
  <img src="assets/icon.svg" alt="Cascade logo" width="64" height="64" />
  <h1>Cascade</h1>
  <p><b>Một giao diện thống nhất cho ba CLI chính thức: <code>agy</code> (Antigravity), <code>claude</code> và <code>codex</code>.</b></p>
  <p>
    <img alt="Version" src="https://img.shields.io/badge/version-0.12.2-2B7DE9?style=flat-square" />
    <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-1f2937?style=flat-square" />
    <img alt="Stack" src="https://img.shields.io/badge/stack-Rust%20%C2%B7%20React%20%C2%B7%20Tauri%20v2-0f172a?style=flat-square" />
  </p>
  <p>
    <a href="#tính-năng-nổi-bật">Tính năng</a> ·
    <a href="#kiến-trúc">Kiến trúc</a> ·
    <a href="#bắt-đầu-nhanh">Bắt đầu nhanh</a> ·
    <a href="#đăng-nhập-cli">Đăng nhập CLI</a> ·
    <a href="#mcp--kit-kiến-thức">MCP &amp; Kit</a> ·
    <a href="#tài-liệu">Tài liệu</a>
  </p>
</div>

---

## Tính năng nổi bật

| Nhóm | Mô tả |
| :--- | :--- |
| **3 CLI một giao diện** | Chuyển đổi mượt giữa `agy`, `claude`, `codex` trong cùng cuộc trò chuyện (Delta Handshake), tự xoay dự phòng khi chạm giới hạn `429`. |
| **Project linh hoạt** | Tạo dự án mới trong Workspace hoặc **liên kết thư mục có sẵn** ở bất kỳ đâu trên máy (`kind: "linked"`); gỡ liên kết không xóa thư mục gốc. |
| **Git Worktree & Review** | Mỗi chat có thể chạy trên nhánh riêng; xem diff theo phạm vi (`Lượt này` / `Chưa commit` / `Commit gần nhất` / `Cả nhánh`) và kéo chọn dòng ghi chú gửi lại cho agent. |
| **Cài đặt 2 cột** | Tab **Tổng quan** (4 KPI + mức dùng theo CLI), **Tầng Model** 3 cột (`agy \| claude \| codex`) kèm đếm usage, **Điều phối & Ngữ cảnh** và định tuyến vai trò. |
| **MCP toàn diện** | Bật/tắt danh mục gợi ý (Context7, GitHub, Playwright, Chrome DevTools, Memory, SQLite, Stitch), thêm **MCP tùy chỉnh (HTTP/stdio)** mã hóa khóa, và quét **MCP cài ngoài**. |
| **Giao diện gọn, mượt** | Responsive từ `390px` đến màn rộng, hỗ trợ thẻ câu hỏi tương tác, bảng Kanboard, xem tệp nhanh, và thẻ nhắc **Chưa có báo cáo** (`.ai/REPORT-*.html`). |

## Kiến trúc

```mermaid
flowchart LR
  UI["UI (Tauri v2 Desktop / Web)"] --> SRV["Cascade Server (Rust Axum + SQLite WAL)"]
  SRV --> CLI["CLI chính chủ: agy · claude · codex"]
  SRV --> WS["Workspace / Thư mục liên kết / Worktree"]
  SRV --> MCP["MCP (Preset · Tùy chỉnh · External)"]
```

## Bắt đầu nhanh

### Cách 1 — Ứng dụng Desktop (Windows & macOS, khuyên dùng cá nhân)
- Tải bộ cài `.msi`/`.exe` (Windows) hoặc `.dmg`/`.app` (macOS Universal) từ mục [Releases](https://github.com/Tb3c123/Cascade/releases) (build tự động qua [desktop-release.yml](.github/workflows/desktop-release.yml)).
- Chạy **Local-first**: không cần Docker hay mở trình duyệt, tự bind `127.0.0.1` cổng động và **tự đăng nhập** khi chạy cục bộ (`CASCADE_LOCAL_DESKTOP=1`).
- Thêm hoặc liên kết thư mục mã nguồn bằng hộp thoại chọn thư mục gốc của hệ điều hành ngay trên thanh bên.

### Cách 2 — Docker (Linux, Server, NAS)
Cần [Docker](https://docs.docker.com/get-docker/) (kèm Compose) và Git.

```bash
git clone https://github.com/Tb3c123/Cascade.git && cd Cascade
./install/cascade.sh install        # Windows (PowerShell): .\install\cascade.ps1 install
```

Mở `http://localhost:8098`, đặt mật khẩu và quét mã xác thực hai bước (**TOTP**) ngay lần đầu — ai mở trước sẽ là chủ.

| Lệnh (`./install/cascade.sh <lệnh>`) | Công dụng |
| :--- | :--- |
| `install` | Kéo/build image, khởi chạy container và gọi `cascade-login`. |
| `start` / `stop` | Khởi động hoặc dừng dịch vụ (dữ liệu vẫn giữ trong volume). |
| `update` | `git pull --ff-only`, cập nhật image và khởi chạy lại. |
| `status` / `logs` | Xem trạng thái container, đăng nhập CLI và nhật ký trực tiếp. |
| `login [agy\|claude\|codex]` | Đăng nhập các CLI còn thiếu hoặc đăng nhập lại một CLI cụ thể. |

## Đăng nhập CLI

Mỗi máy đăng nhập một lần bằng luồng chính chủ (nằm trong volume `cascade-home`, cập nhật không mất; **không** chép token giữa các máy):
- Trên giao diện, bấm **chip hạn mức** trên thanh trên cùng để mở hộp **Quản lý CLI** (trạng thái, gói, hạn mức, phiên bản).
- **`codex`**: đăng nhập ngay trong hộp bằng **mã thiết bị** (cần bật trong bảo mật ChatGPT; đăng nhập lại sẽ đăng xuất phiên cũ ngay).
- **`claude` & `agy`**: đăng nhập trong terminal (`cascade-login`) vì điều khoản nhà cung cấp không cho trung chuyển mã đăng nhập; Cascade chỉ đọc trạng thái.
- **Terminal web** (cuối hộp Quản lý CLI): mặc định tắt, bật và mỗi lần mở đều cần mã TOTP; tự đóng sau 10 phút nghỉ hoặc 30 phút. Khóa hẳn bằng `CASCADE_TERMINAL=off`.
- **Dùng API key**: hỗ trợ cho `claude` (lưu mã hóa) và `codex` (chuyển thẳng cho codex tự lưu).

## MCP & Kit kiến thức

- **MCP** (`Cài đặt › MCP`): bật preset gợi ý, bấm **+ Thêm MCP mới** (HTTP hoặc `stdio`), bấm **Kiểm tra** (`initialize` + `tools/list`) và xem mục **MCP cài ngoài**. Khóa được mã hóa bằng khóa chủ và không trả lại qua API. Image Docker có sẵn Chromium cho Playwright / Chrome DevTools.
- **Kit kiến thức** (`workspace/shared`): luật nhóm, skill, mẫu dùng chung. Lần chạy đầu:
  - Đặt `CASCADE_KIT_REPO` (URL git, thêm `CASCADE_KIT_SUBDIR` nếu kit nằm trong thư mục con) để clone repo riêng của bạn.
  - Để trống hoặc clone lỗi: Cascade chép kit mẫu đi kèm (`seed/shared`) và tạo repo git cục bộ để bạn commit phần sửa.

## Dữ liệu & Biến môi trường

| Dữ liệu | Bản Docker | Bản Desktop (Win/Mac) |
| :--- | :--- | :--- |
| Hội thoại, khóa mã hóa | Volume `cascade-data` | Thư mục AppData của hệ điều hành |
| Đăng nhập CLI | Volume `cascade-home` | Thư mục người dùng của OS (`~/.claude`, `~/.codex`…) |
| Workspace mặc định | `./workspace` (`CASCADE_WORKSPACE`) | `~/Cascade-workspace` (+ các thư mục liên kết) |

> `docker compose down -v` sẽ **xóa sạch** cả hai volume Docker.

| Biến môi trường | Mặc định | Ý nghĩa |
| :--- | :--- | :--- |
| `CASCADE_PORT` | `8098` | Cổng HTTP (`0` = cổng động trên Desktop). |
| `CASCADE_BIND` | `127.0.0.1` | Đặt `0.0.0.0` chỉ trong mạng tin cậy (HTTP không mã hóa). |
| `CASCADE_DATA_DIR` | `~/.cascade` | Thư mục lưu SQLite, khóa chủ và tệp đính kèm. |
| `CASCADE_WORKSPACE_ROOT` | `~/Cascade-workspace` | Thư mục gốc chứa các dự án. |
| `CASCADE_SHARED_DIR` | `<workspace>/shared` | Đường dẫn kit kiến thức dùng chung. |
| `CASCADE_TERMINAL` | *(bật theo TOTP)* | Đặt `off` để khóa hẳn terminal web. |
| `CASCADE_LOCAL_DESKTOP` | *(tắt)* | Đặt `1` để bind `127.0.0.1` và tự đăng nhập cục bộ. |

## Giới hạn hiện tại

- Chế độ **Plan** và **Edit** của `codex` cần sandbox `bwrap`; bản Docker tiêu chuẩn không bật nên hãy dùng **Auto**.
- Bộ cài Desktop Windows/macOS hiện chưa ký code-signing (có thể cần bấm xác nhận lần đầu trên SmartScreen / Gatekeeper).
- Cấu hình triển khai cho NAS (CasaOS) nằm riêng tại [casaos-compose.yml](casaos-compose.yml).

## Phát triển & Kiểm tra

```bash
(cd backend && cargo test)
(cd frontend && npm ci && npm run typecheck && npm run knip && CASCADE_DIST_DIR=/tmp/cascade-dist npm run build)
python3 -m unittest discover -s backend/tests -p "test_*.py"
```

## Tài liệu

| Tài liệu | Nội dung |
| :--- | :--- |
| [docs/01-spec.md](docs/01-spec.md) | Đặc tả sản phẩm & phạm vi |
| [docs/02-architecture.md](docs/02-architecture.md) | Kiến trúc Rust/React, luồng SSE, STRIDE |
| [docs/03-api-and-schema.md](docs/03-api-and-schema.md) | API HTTP & schema SQLite |
| [docs/04-orchestrator-and-models.md](docs/04-orchestrator-and-models.md) | Điều phối, tầng model & quota |
| [docs/05-deploy-and-cloudflare.md](docs/05-deploy-and-cloudflare.md) | Triển khai & Cloudflare Tunnel |
| [docs/06-integrations-and-ui.md](docs/06-integrations-and-ui.md) | Tích hợp UI, Slash Menu, Kanboard, FileReader |
| [DESIGN.md](DESIGN.md) · [CHANGELOG.md](CHANGELOG.md) · [AGENTS.md](AGENTS.md) | Hệ thống thiết kế, lịch sử phiên bản & quy ước đóng góp |
