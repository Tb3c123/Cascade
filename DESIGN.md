# Cascade — DESIGN.md

> Hệ thống thiết kế nguồn chân lý cho Cascade: giao diện chat hợp nhất điều phối 3 CLI AI
> (**agy**, **claude**, **codex**) trên các Workspace của PO. Mọi UI (Prototype, React/Tailwind)
> PHẢI bám tệp này. Prototype tham chiếu: `docs/prototype/`.

---

## 1. Visual Theme & Atmosphere

**Định vị:** *Minimal AI Workspace* — tinh gọn như Linear, ấm áp và có chiều sâu như Claude,
sắc nét chuẩn developer-grade (mono rõ, số liệu thẳng cột, trạng thái minh bạch).

- **Mặc định Dark Mode** (`data-theme` không đặt = dark). Light Mode là bản cân bằng ngang hàng,
  không phải bản "đảo màu": bề mặt ngà ấm, chữ than chì, viền mềm.
- **Ngôn ngữ:** 100% tiếng Việt tự nhiên, xưng hô trung tính ("Bạn"), động từ ngắn ("Gửi", "Dừng",
  "Sao chép"). Thuật ngữ kỹ thuật giữ nguyên tiếng Anh khi đó là tên riêng: CLI, Model, Effort,
  Plan, Edit, Auto, Turbo, Auto-Failover, TOTP, Workspace.
- **Cảm giác:** yên tĩnh, tập trung vào nội dung hội thoại; màu chỉ xuất hiện để *mang nghĩa*
  (CLI nào đang trả lời, hạn mức còn bao nhiêu, quyền ghi hay chỉ đọc).
- **Mật độ:** vừa phải — 1 hàng sidebar 36px, nút 32px, khoảng thở 12–16px. Không nhồi chữ.
- **Từ khóa cảm xúc:** điềm tĩnh · chính xác · đáng tin · ấm.

---

## 2. Color Palette & Roles

Tất cả màu khai báo bằng **OKLCH** (nguồn) + **Hex** (fallback/tham chiếu). Tên token dùng chung
cho cả 2 theme; chỉ giá trị thay đổi. Tỷ lệ tương phản ghi theo nền `--bg` của theme tương ứng.

### 2.1 Bề mặt & Viền

| Token | Vai trò | Dark (OKLCH / Hex) | Light (OKLCH / Hex) |
|---|---|---|---|
| `--bg` | Nền ứng dụng, vùng chat | `oklch(0.165 0.004 286)` `#0B0D12` | `oklch(0.985 0.003 85)` `#FBFAF8` |
| `--surface` | Sidebar, topbar, composer | `oklch(0.195 0.005 286)` `#11141C` | `oklch(0.965 0.004 85)` `#F4F3F0` |
| `--card` | Thẻ tin nhắn AI, code, tool log | `oklch(0.225 0.006 286)` `#161B26` | `oklch(1 0 0)` `#FFFFFF` |
| `--elevated` | Popover, modal, menu | `oklch(0.255 0.007 286)` `#1B2130` | `oklch(1 0 0)` `#FFFFFF` |
| `--hover` | Nền hover hàng/nút ghost | `oklch(0.27 0.007 286)` `#222A3B` | `oklch(0.935 0.004 85)` `#EBEAE6` |
| `--border` | Viền hairline 1px | `oklch(0.29 0.008 286)` `#242B3A` | `oklch(0.91 0.005 85)` `#E5E3DE` |
| `--border-strong` | Viền input focus-within, phân tách mạnh | `oklch(0.36 0.01 286)` `#343D52` | `oklch(0.84 0.006 85)` `#D2D0CA` |

### 2.2 Cấp bậc chữ (WCAG AA ≥ 4.5:1)

| Token | Dùng cho | Dark | Tương phản | Light | Tương phản |
|---|---|---|---|---|---|
| `--text` | Nội dung chính, tiêu đề | `oklch(0.94 0.003 286)` `#EDEDEF` | 16.4:1 | `oklch(0.22 0.005 286)` `#1B1B1F` | 16.8:1 |
| `--text-2` | Mô tả, nhãn phụ | `oklch(0.77 0.01 286)` `#B4B4BC` | 9.3:1 | `oklch(0.42 0.008 286)` `#4A4A52` | 8.6:1 |
| `--text-3` | Timestamp, placeholder, meta | `oklch(0.64 0.012 286)` `#8E8E98` | 5.8:1 | `oklch(0.52 0.01 286)` `#66666F` | 5.6:1 |
| `--text-inv` | Chữ trên nút Primary | `#111113` | — | `#FBFAF8` | — |

> `--text-3` là mức thấp nhất được phép cho chữ. Không dùng xám nhạt hơn cho nội dung đọc được.
> Nút **Primary** = nền `--text`, chữ `--text-inv` (kiểu Linear) — tránh thêm một màu thương hiệu
> cạnh tranh với 3 màu CLI.

### 2.3 Màu ngữ nghĩa 3 CLI

Mỗi CLI có 3 sắc độ: `fg` (chữ/icon, đạt AA trên `--bg`), `bg` (nền badge/viền trái ~14% alpha),
`line` (viền 1px ~35% alpha).

| CLI | Ý nghĩa | Dark `fg` | Light `fg` | Nền badge (dark / light) |
|---|---|---|---|---|
| **agy** | indigo/violet — nhanh, khám phá | `oklch(0.70 0.15 282)` `#9590F7` (6.9:1) | `oklch(0.49 0.2 282)` `#5446D4` (7.1:1) | `#9590F724` / `#5446D41A` |
| **claude** | amber/terracotta — ấm, suy luận | `oklch(0.72 0.13 48)` `#E58E62` (7.6:1) | `oklch(0.53 0.14 42)` `#AE4F27` (5.6:1) | `#E58E6224` / `#AE4F271A` |
| **codex** | emerald/teal — kỹ thuật, review | `oklch(0.75 0.13 168)` `#3FC6A0` (9.3:1) | `oklch(0.50 0.1 172)` `#0B7A61` (5.4:1) | `#3FC6A024` / `#0B7A611A` |

Quy tắc: avatar tròn 24px chữ cái đầu (`A`, `C`, `X`) màu `fg` trên nền `bg`; viền trái 2px của
thẻ tin nhắn AI dùng `line`. **Không** tô cả bong bóng bằng màu CLI.

### 2.4 Chế độ thực thi (Plan / Edit / Auto / Turbo)

| Token | Ý nghĩa | Dark | Light | Icon |
|---|---|---|---|---|
| `--mode-plan` | **Plan** — Chỉ đọc, phân tích, lập kế hoạch | `oklch(0.74 0.12 245)` `#6AAEF7` | `oklch(0.45 0.16 255)` `#1B5BC0` | ổ khóa |
| `--mode-edit` | **Edit** — Tự sửa tệp Workspace, hạn chế shell | `oklch(0.75 0.13 168)` `#3FC6A0` | `oklch(0.45 0.11 172)` `#0A6C56` | bút chì |
| `--mode-auto` | **Auto** *(Mặc định)* — Tự duyệt an toàn | `oklch(0.82 0.14 82)` `#E8B931` | `oklch(0.47 0.12 75)` `#885709` | tia sét |
| `--mode-turbo` | **Turbo** — Bỏ qua hỏi duyệt & sandbox ⚠️ | `oklch(0.74 0.17 25)` `#F57B75` | `oklch(0.48 0.20 25)` `#BA1C28` | cảnh báo |

Badge luôn có **icon + nhãn** ("Plan" / "Edit" / "Auto" / "Turbo"), không chỉ dựa vào màu. Tooltip hiển thị đúng cờ CLI đang chạy (ví dụ `agy --mode auto`).

### 2.5 Trạng thái Quota

| Token | Ngưỡng dùng | Dark | Light |
|---|---|---|---|
| `--ok` | < 70% đã dùng | `oklch(0.74 0.15 150)` `#4CC26B` | `oklch(0.50 0.13 150)` `#1A7F37` |
| `--warn` | 70–89% | `oklch(0.82 0.14 85)` `#E8B931` | `oklch(0.55 0.12 75)` `#9A6700` |
| `--danger` | ≥ 90% hoặc đang Cooldown | `oklch(0.70 0.17 25)` `#F2706A` | `oklch(0.53 0.2 25)` `#CF222E` |

Thanh quota: track `--border`, fill màu trạng thái; luôn kèm con số `%` dạng `tabular-nums`.

### 2.6 Focus & Lựa chọn

- `--focus`: `#9590F7` (dark) / `#5446D4` (light) — vòng `outline: 2px solid; outline-offset: 2px`.
- Hàng đang chọn trong sidebar: nền `--hover` + chữ `--text`, không đổi màu chữ sang accent.

---

## 3. Typography Rules

### 3.1 Font stack (an toàn dấu tiếng Việt, không tải CDN)

```css
--font-sans: "Inter", system-ui, -apple-system, "Segoe UI", Roboto, "Noto Sans",
             "Helvetica Neue", Arial, sans-serif;
--font-mono: "JetBrains Mono", ui-monospace, "SF Mono", "Cascadia Code", Menlo,
             Consolas, "Liberation Mono", monospace;
```

Inter và JetBrains Mono đi kèm trong `frontend/src/fonts` (OFL 1.1, bộ Latin và tiếng Việt); fallback hệ thống đều hỗ trợ đầy đủ
dấu chồng (ặ, ữ, ỗ). Bật `font-feature-settings: "cv11", "ss01"` cho Inter khi có.

### 3.2 Thang kích thước

| Token | px / line-height | Weight | Dùng cho |
|---|---|---|---|
| `--fs-xs` | 12 / 16 | 500 | Badge, timestamp, nhãn ngôn ngữ code |
| `--fs-sm` | 13 / 18 | 400–500 | Sidebar, chip quota, nút, tool log |
| `--fs-base` | 15 / 24 (1.6) | 400 | Nội dung tin nhắn, composer |
| `--fs-md` | 16 / 24 | 600 | Tiêu đề thread trên topbar, tiêu đề modal phụ |
| `--fs-lg` | 20 / 28 | 600 | Tiêu đề modal Đăng nhập |
| `--fs-code` | 13 / 20 | 400 | Khối code (mono) |
| `--fs-otp` | 22 / 28 | 600 | Ô nhập TOTP (mono) |

- **Line-height tối thiểu 1.5** cho chữ tiếng Việt để dấu không chạm dòng trên.
- `letter-spacing`: 0 cho body; `-0.01em` cho ≥ 16px; **không** viết HOA toàn bộ câu tiếng Việt
  (chỉ nhãn ngắn ≤ 2 từ như "RUST" trên code block, `letter-spacing: 0.04em`).
- **`font-variant-numeric: tabular-nums`** bắt buộc cho: % quota, chi phí `$`, thời gian reset,
  timestamp tin nhắn, đếm ngược Cooldown, ô OTP.
- **Measure:** nội dung tin nhắn `max-width: 65ch`; cột chat tối đa `760px`.

---

## 4. Component Stylings

### 4.1 Sidebar (Cây Dự án / Hội thoại kiểu Antigravity)
- Rộng 260px, nền `--surface`, viền phải hairline.
- Trên cùng: logo, tên "Cascade" (16/600), dòng phụ mono và nhãn phiên bản bên phải (rê chuột xem giờ build).
- Nút toàn chiều ngang **"+ Cuộc trò chuyện mới"** (`#new-thread`, cao 36px, nền `--primary`, chữ `--primary-fg`; nút màu đậm duy nhất của sidebar): tạo hội thoại **tự do** (`ws = null`) không gắn với bất kỳ dự án nào.
- Ô **Tìm kiếm** 32px: icon kính lúp, placeholder "Tìm kiếm…", lọc tức thì cả tên dự án lẫn tiêu đề.
- **Mục "Dự án"** (có nút thu gọn/mở rộng toàn bộ ở bên phải): gom từng Project thật trong `<WORKSPACE_ROOT>/`:
  - Hàng Project: icon thư mục + tên Project (bấm để đóng/mở) + **một nút** bên phải: mặc định là số hội thoại, rê chuột hoặc focus đổi thành `⋮`, bấm mở menu "Cuộc trò chuyện mới" / "Xóa dự án". Không thêm nút thứ hai vào hàng này.
  - Hàng hội thoại thụt lề 1 dòng (30px): chấm màu CLI + tiêu đề (ellipsis) + mốc thời gian ngắn bên phải (`tabular-nums`: `now`, `1m`, `2h`, `2d`). Đang chọn: nền `--hover`, `aria-current="true"`.
- **Mục "Hội thoại"** nằm dưới "Dự án": các hội thoại không thuộc dự án nào. Cuộn riêng và luôn còn thấy, dù cây dự án dài.
- Chân sidebar: avatar, tên (một dòng) và 3 nút (dung lượng, cài đặt, đăng xuất). Luôn nằm trong màn hình; chỉ cây dự án được cuộn.

### 4.2 Topbar + Thanh Quota 3 CLI
- Cao **52px**, cố định (sticky), nền `--surface` + viền dưới hairline.
- Trái: nút menu (chỉ mobile), breadcrumb `Project / Tiêu đề` (hoặc `Tự do / Tiêu đề`), badge chế độ thực thi (`Plan` / `Edit` / `Auto` / `Turbo`).
- Giữa/phải: **3 chip quota** liền nhau: chấm CLI · tên · mini-bar 36×4px · `81%` (tabular).
  Màu mini-bar theo ngưỡng §2.5. CLI đang Cooldown: icon đồng hồ + đếm ngược thay cho %.
- Click/Enter (mọi thiết bị) mở **popover chi tiết** 280px (click lần nữa, click ra ngoài hoặc Esc để đóng;
  hover desktop chỉ đổi nền chip — tránh popover bật ngoài ý muốn):
  - Hạn mức 5 giờ: bar + `%` + "Đặt lại lúc 14:20".
  - Hạn mức Tuần: bar + `%` + "Đặt lại T2 08:00".
  - Chi phí hôm nay / tháng: `$1,24` / `$18,60`.
  - Cooldown: "Không" hoặc "Còn 12 phút" (màu `--danger`).
- Phải cùng: nút gạt theme (icon mặt trời/mặt trăng), `aria-label="Chuyển giao diện Sáng/Tối"`.

### 4.3 Luồng tin nhắn Chat
- Tin **người dùng**: căn phải, nền `--card`, bo 14px, max 85%, không avatar.
- Tin **AI**: căn trái, full-width cột 760px, không bong bóng nền — chỉ header gồm avatar CLI,
  tên CLI (màu `fg`), model + effort (`--text-3`), giờ (tabular). Nội dung `--fs-base`, 65ch.
- **Banner chuyển mạch CLI**: dải ngang giữa 2 tin, viền dashed hairline, icon tia sét,
  ví dụ: "Đã chuyển **agy → claude** · agy chạm 96% hạn mức 5 giờ (Auto-Failover)". Chữ
  `--text-2`, tên CLI tô màu `fg`. Không dùng màu đỏ cảnh báo — đây là thông tin.
- **Trạng thái stream**: con trỏ nhấp nháy 2px màu CLI cuối đoạn; sau khi Dừng hiện nhãn
  "Đã dừng bởi bạn" (`--text-3`, nghiêng).

### 4.4 Khối Code
- Nền `--card` (dark tối hơn: `#141417`), viền hairline, bo 10px.
- Header 32px: nhãn ngôn ngữ (`RUST`, 12px mono, `--text-3`) trái; nút **Sao chép** phải
  (ghost, icon copy → check + "Đã chép" 1.5s, `aria-live="polite"`).
- Thân: `--fs-code`, `overflow-x: auto` (chỉ cuộn trong khối — không làm tràn trang), `tab-size: 4`.

### 4.5 Tool / Activity Log (thu gọn)
- Mặc định **đóng**. Nút `.tool-log-toggle` toàn chiều ngang: chevron xoay 90° khi mở,
  "Đã chạy 4 công cụ · 6,2 giây", `aria-expanded`.
- Mở: danh sách mono 13px, mỗi dòng: icon trạng thái (✓ `--ok`, ! `--warn`, × `--danger`),
  tên công cụ (`read_file`, `cargo check`), tham số rút gọn, thời lượng phải (tabular).

### 4.6 Composer
- Khung nổi đáy vùng chat, nền `--card`, viền `--border` → `--border-strong` khi focus-within, bo 14px.
- Textarea tự giãn 1–8 dòng, placeholder "Nhắn cho agy… (Enter để gửi, Shift+Enter xuống dòng)".
- Hàng điều khiển (wrap trên mobile), thứ tự:
  1. **Chọn Workspace** (select có icon thư mục).
  2. **Chế độ thực thi 4 nấc** — segmented 4 ô (`Plan` · `Edit` · `Auto` · `Turbo`), ô đang chọn dùng token màu + icon tương ứng và tooltip báo rõ cờ của CLI đang chọn.
  3. **Chọn CLI** (chấm màu) → **Model** (phụ thuộc CLI) → **Effort** (Thấp / Vừa / Cao).
  4. **Công tắc Auto-Failover** (switch 28×16, `role="switch"`, nhãn "Tự chuyển CLI").
  5. **Đính kèm** tệp/ảnh (icon kẹp giấy; chip tệp hiện trên textarea, có nút ×).
  6. **Gửi** (Primary tròn 32px, icon mũi tên) ↔ **Dừng** (nền `--danger`, icon vuông) khi đang stream.
- Gửi bị vô hiệu khi textarea rỗng và không có tệp.

### 4.7 Thẻ / Modal Đăng nhập + TOTP 2FA
- Modal 400px, nền `--elevated`, bo 16px, bóng `--shadow-lg`, backdrop `rgb(0 0 0 / 55%)` + blur 4px.
- Bước 1: "Đăng nhập Cascade" — Email, Mật khẩu, nút "Tiếp tục".
- Bước 2: "Xác thực 2 lớp" — mô tả "Nhập mã 6 số từ ứng dụng Authenticator", **6 ô** 44×52px mono
  22px tabular, tự nhảy ô, dán cả 6 số, Backspace lùi ô; dòng đếm ngược "Mã mới sau 24 giây".
- Lỗi: viền ô `--danger` + thông báo "Mã không đúng, vui lòng thử lại" (`role="alert"`).
- Đóng bằng nút ×, phím Esc, click backdrop. Focus trap trong modal.

### 4.8 Nút & Trạng thái chung
- Kích cỡ: 32px (mặc định), 28px (compact), 36px (mobile chạm ≥ 36 + padding vùng chạm 44).
- Biến thể: **Primary** (nền `--text`), **Ghost** (trong suốt, hover `--hover`), **Danger** (`--danger`).
- Bo góc: 8px nút/input, 10px code/tool, 14px tin/ composer, 16px modal, 999px chip/switch.
- Chuyển động: 120–160ms `cubic-bezier(0.2, 0, 0, 1)`; tôn trọng `prefers-reduced-motion`.

---

## 5. Layout Principles

### 5.1 Desktop (≥ 769px, chuẩn 1280px)
```
┌──────────────┬───────────────────────────────────────────────┐
│ Sidebar 260  │ Topbar 52px (sticky): tiêu đề · quota ×3 · ☾  │
│ - tìm kiếm   ├───────────────────────────────────────────────┤
│ - chip WS    │  Luồng chat (cuộn riêng) — cột 760px căn giữa │
│ - threads    │                                               │
│ - user/2FA   │  Composer (dính đáy, cùng cột 760px)          │
└──────────────┴───────────────────────────────────────────────┘
```
- `grid-template-columns: 260px minmax(0, 1fr)`; chiều cao `100dvh`; chỉ vùng chat cuộn.
- Lưới khoảng cách 4px: 4 · 8 · 12 · 16 · 24 · 32. Padding vùng chat 24px ngang.

### 5.2 Mobile (≤ 768px, chuẩn 390px PWA)
- Sidebar thành **off-canvas drawer** 84vw (tối đa 300px) trượt từ trái, scrim `rgb(0 0 0/50%)`;
  mở bằng `#mobile-menu-btn`, đóng bằng scrim / Esc / chọn thread.
- Topbar 52px: menu · tiêu đề (ellipsis) · quota thu gọn (chỉ chấm + %, ẩn tên & mini-bar) · theme.
- Composer: hàng điều khiển cuộn ngang 1 dòng; padding đáy `env(safe-area-inset-bottom)`.
- `height: 100dvh`, `overflow-x: hidden` ở `body`, mọi phần tử con `min-width: 0` → **0 tràn ngang**.

---

## 6. Depth & Elevation

| Cấp | Bề mặt | Viền | Bóng |
|---|---|---|---|
| 0 | `--bg` (vùng chat) | — | Không |
| 1 | `--surface` (sidebar/topbar) | hairline `--border` | Không |
| 2 | `--card` (code, tool log, composer, tin người dùng) | hairline `--border` | Không |
| 3 | `--elevated` (popover quota) | hairline `--border-strong` | `--shadow-md` |
| 4 | `--elevated` (modal 2FA) | hairline `--border` | `--shadow-lg` + backdrop |

- `--shadow-md` dark: `0 8px 24px rgb(0 0 0 / 45%)`; light: `0 8px 24px rgb(20 20 30 / 10%)`.
- `--shadow-lg` dark: `0 24px 64px rgb(0 0 0 / 60%)`; light: `0 24px 64px rgb(20 20 30 / 16%)`.
- Phân tầng bằng **độ sáng bề mặt + viền 1px**, không dùng bóng cho thẻ thường.

---

## 7. Do's & Don'ts

**Nên**
- Dùng màu CLI đúng nghĩa và nhất quán ở avatar, chip quota, banner, select CLI.
- Viết nhãn tiếng Việt ngắn, có dấu đầy đủ: "Sao chép", "Đã chép", "Dừng", "Chỉ đọc".
- Đặt số liệu bằng `tabular-nums`; dùng định dạng Việt: `1,24 $`/`$1,24`, giờ `14:20`, ngày `T2`.
- Kiểm tra tương phản cả 2 theme; trạng thái luôn có icon/chữ kèm màu.
- Giữ một cột đọc 760px; khoảng thở rộng thay vì đường kẻ dày.

**Không nên (tránh "AI slop")**
- ❌ Gradient tím-xanh rực, glassmorphism dày, glow neon, emoji trang trí trong UI.
- ❌ Bóng đổ cho mọi thẻ; bo góc > 16px; viền 2px quanh mọi khối.
- ❌ Câu dịch máy/kiểu Anh ("Hãy bắt đầu hành trình AI của bạn!"), viết HOA cả câu.
- ❌ Chữ xám < 4.5:1, chữ trên nền màu CLI bão hòa.
- ❌ Nhồi mọi thông tin quota lên topbar — chi tiết để trong popover.
- ❌ Tải font/icon qua CDN; icon raster mờ — chỉ dùng inline SVG stroke 1.75px.
- ❌ Cuộn ngang cả trang trên mobile (bảng/code phải tự cuộn trong khối).

---

## 8. Responsive Behavior

| Hạng mục | Desktop 1280px | Mobile 390px (PWA) |
|---|---|---|
| Sidebar | Cố định 260px | Drawer off-canvas, `transform: translateX(-100%)` → `0` |
| Topbar | 52px, quota đầy đủ (tên + bar + %) | 52px, quota thu gọn (chấm + %) |
| Popover quota | Neo dưới chip, 280px | Neo dưới topbar, `left/right: 12px` |
| Cột chat | 760px căn giữa, padding 24px | 100%, padding 12px |
| Composer | 1 hàng điều khiển, wrap khi chật | Hàng điều khiển cuộn ngang, nút Gửi luôn hiển thị |
| Modal 2FA | 400px giữa màn | `calc(100vw - 24px)`, ô OTP 40×48px |
| Chiều cao | `100dvh` | `100dvh` + `safe-area-inset` |

- Breakpoint duy nhất: `768px`. Ưu tiên `min()`/`clamp()` thay cho nhiều breakpoint.
- Vùng chạm tối thiểu 40×40px trên mobile. PWA: `theme-color` = `--surface` theo theme.
- `prefers-reduced-motion`: tắt trượt drawer & nhấp nháy con trỏ (thay bằng hiện/ẩn ngay).

---

## 9. Agent Prompt Guide (React + Tailwind)

1. **Token trước, component sau:** ánh xạ biến CSS §2 vào `tailwind.config` →
   `colors: { bg: 'var(--bg)', surface: 'var(--surface)', cli: { agy: 'var(--agy)', ... } }`.
   Theme bằng thuộc tính `data-theme="light"` trên `<html>` (`darkMode: ['selector', '[data-theme="dark"]']`
   hoặc mặc định dark). Không hard-code hex trong component.
2. **Component tối thiểu:** `Sidebar`, `ThreadItem`, `QuotaChip`, `QuotaPopover`, `MessageList`,
   `Message`, `SwitchBanner`, `CodeBlock`, `ToolLog`, `Composer`, `ModeToggle`, `FailoverSwitch`,
   `AuthModal`, `OtpInput`. Mỗi tệp ≤ 150 dòng.
3. **Hook kiểm thử giữ nguyên:** `#theme-toggle`, `#open-auth-preview`, `#auth-modal`,
   `#mobile-menu-btn`, `.tool-log-toggle` (dùng `id`/`className` hoặc `data-testid` tương đương).
4. **A11y:** `aria-expanded` cho tool log/drawer/popover, `role="switch"` + `aria-checked` cho
   Auto-Failover, `role="radiogroup"` cho RW/RO & Effort, `aria-live` cho stream & "Đã chép".
5. **Stream SSE:** render token tăng dần vào tin AI cuối; nút Gửi → Dừng; `AbortController` khi Dừng,
   giữ phần đã nhận và gắn nhãn "Đã dừng bởi bạn".
6. **Văn bản:** lấy từ một file `vi.ts` duy nhất; không ghép chuỗi tiếng Việt trong JSX.
7. **Kiểm tra trước khi giao:** Playwright chụp 1280×800 & 390×844 cả 2 theme; assert
   `document.documentElement.scrollWidth <= innerWidth`; axe-core 0 lỗi contrast.
