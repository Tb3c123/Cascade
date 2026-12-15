# Core Guardrails (3-CLI Shared)

- Mọi file code/docs/test/script `<= 150` dòng (chống lách `;`).
- Lazy-Load 105 skills qua `/mnt/disk1/Workspace/shared/dev_skills/CATALOG.md` (chỉ mở 1-2 skill cần dùng).
- Phân công 3-CLI: `agy`=Plan/UI (`.ai/PLAN.md`), `claude`=Core Code, `codex`=Review (`git diff <= 250` dòng → `.ai/REVIEW.md`, cấm đọc full repo).
- Luôn cập nhật cột & comment `<= 5` dòng lên Kanboard (`--author dept-dev`) khi bắt đầu, sửa đổi hoặc xong task.
- **OmniChat-Aware:** Khi có `OMNICHAT_INTERNAL_URL`, ưu tiên MCP `delegate_to_cli` (hoặc `cli_dispatch`) để stream `SubAgentCard`; cấm tự spawn `agy -p` tạo conversation mồ côi.
- Đẩy cache test/lint/build vào `/tmp` (`PYTHONDONTWRITEBYTECODE=1`, `/tmp/.ruff_cache`, `/tmp/.pytest_cache`).
- Tuân thủ ToS Multi-CLI: chỉ gọi binary chính chủ (`agy`, `claude`, `codex`), không proxy/extract OAuth token.
