# Changelog — Cascade 0.10

## [0.10.2] — 20/12/2026
- Chuyển động mượt & hiệu năng chat dài theo Orca (giai đoạn 3): thêm token `--dur-1/2/3`, `--ease-out`, tin mới mờ dần trượt 4px, `content-visibility: auto`, trượt khung phải, hiệu ứng ánh sáng lướt cho bước công cụ đang chạy, View Transitions khi đổi chat (tắt hết khi chọn giảm chuyển động).
- Bước công cụ (`ToolLog`) tự mở khi đang chạy và mặc định thu gọn 1 dòng khi đã xong.
- Sửa lỗi deploy `0.10.1`: bỏ cờ `DOCKER_BUILDKIT=1` (vì docker CLI tĩnh trong container không có plugin `buildx`), giữ `KEEP_BUILD_CACHE=20GB` và `--filter until=48h`.

## [0.10.1] — 20/12/2026
- Responsive 3 mức theo Orca (giai đoạn 2): màn `769–1279px` khung phải phủ lên chat thay vì ép chat; mobile `≤768px` khung phải toàn màn hình, nút topbar/tab tối thiểu 38–40px, quota thu thành chấm màu, thêm container query cho `.main`.
- Tách bundle JS (lazy-load `OverviewHost`, `OrchestratorModal`, `KitPage`, `StoragePage`, `KanboardDrawer`): chunk chính giảm xuống `443 KB`.
- Tăng tốc deploy: bật `DOCKER_BUILDKIT=1`, nâng giới hạn build cache từ `8GB` lên `20GB` và chỉ prune layer cũ hơn `48h` (tránh tải/build lại các layer Chromium/CLI/Rust mỗi lần sửa UI).
