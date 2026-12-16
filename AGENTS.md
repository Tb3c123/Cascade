# Cascade — Project Identity (`AGENTS.md`)

> **BẮT BUỘC ĐẦU PHIÊN:** Đọc ngay tệp luật gốc `/mnt/disk1/Workspace/shared/templates/DEV_TEAM_RULES.md` để nạp quy trình 11 Micro-Agents, mục lục 104 Skills (`/mnt/disk1/Workspace/shared/dev_skills/CATALOG.md`) và toàn bộ Guardrails mới nhất.

- **Định danh Dự án:** `cascade` (`Cascade`) — Bộ nhớ riêng: `./memory/MEMORY.md`.
- **Đánh giá Plugin khi Khởi động:** Lead tự đánh giá quy mô để đề xuất PO bật hoặc bỏ qua `agy plugin install https://github.com/obra/superpowers` (chỉ bật cho dự án lớn, giữ nhẹ ngữ cảnh) và chỉ gợi ý `scenario-labs/skills` nếu làm Game/3D/AI Media.
- **Hệ thống Thiết kế (`DESIGN.md`):** Nếu có `./DESIGN.md` tại gốc dự án, `dev-ux-ui`/`dev-frontend` bắt buộc đọc và bám sát trước khi dựng Prototype/UI (dùng skill `design-md-system`).
- **Bảng Kanboard riêng:** Project `#6` (`docker exec homenas-watchdog python3 -m shared.tools.kanboard_client.cli --project-id 6 ... --author dept-dev`).
- **Phát hành:** Mỗi phiên bản phải có mục `## [x.y.z]` trong `CHANGELOG.md`; `scripts/deploy_when_idle.py` từ chối deploy nếu thiếu và tự ghi thẻ Kanboard khi xong. Việc không deploy vẫn phải ghi Kanboard tay (bỏ `--author` khi tạo).
- **Tự học Hermes (`💾 Memory`):** `python3 /mnt/disk1/Workspace/shared/tools/memory_manager/cli.py add --dept cascade --fact "..."`.
- **Hoàn thành một việc (PO 16/12):** build → test (`/verify`, `cargo test`, `tsc`, `knip`) → commit → push `origin main` (https://github.com/Tb3c123/Cascade, repo công khai: không commit bí mật, token, IP hay dữ liệu cá nhân).
