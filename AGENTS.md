# Cascade — Hướng dẫn cho agent

> Nếu có tệp `AGENTS.local.md` ở gốc repo, đọc tệp đó trước: nó chứa quy trình riêng của máy này và được ưu tiên hơn. Không có thì bỏ qua.

Cascade là giao diện web chung cho ba CLI `agy`, `claude`, `codex`: backend Rust (Axum, SQLite), frontend React/Vite. Xem `README.md` để cài, `docs/02-architecture.md` để hiểu kiến trúc, `DESIGN.md` trước khi sửa giao diện.

## Quy ước
- Mỗi tệp mã, tài liệu, test tối đa 150 dòng (trừ `DESIGN.md` và tệp khóa phiên bản).
- Giao diện và thông báo viết bằng tiếng Việt.
- Không ghi cứng đường dẫn của một máy cụ thể. Dùng `CASCADE_DATA_DIR`, `CASCADE_WORKSPACE_ROOT`, `CASCADE_SHARED_DIR`.
- Repo công khai: không commit bí mật, token, IP hay dữ liệu cá nhân.
- Mỗi phiên bản có mục `## [x.y.z]` trong `CHANGELOG.md`.

## Kiểm tra trước khi commit
```bash
(cd backend && cargo test)
(cd frontend && npm ci && npm run typecheck && npm run knip && CASCADE_DIST_DIR=/tmp/cascade-dist npm run build)
python3 -m unittest discover -s backend/tests -p "test_*.py"
```
