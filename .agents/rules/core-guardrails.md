# Core Guardrails (3-CLI Shared)

- Mọi file code/docs/test/script `<= 150` dòng (chống lách `;`).
- Lazy-Load 105 skills qua `/mnt/disk1/Workspace/shared/dev_skills/CATALOG.md` (chỉ mở 1-2 skill cần dùng).
- Phân công 3-CLI: `agy`=Plan/UI (`.ai/PLAN.md`), `claude`=Core Code, `codex`=Review (`git diff <= 250` dòng → `.ai/REVIEW.md`, cấm đọc full repo).
- Đẩy cache test/lint/build vào `/tmp` (`PYTHONDONTWRITEBYTECODE=1`, `/tmp/.ruff_cache`, `/tmp/.pytest_cache`).
- Tuân thủ ToS Multi-CLI: chỉ gọi binary chính chủ (`agy`, `claude`, `codex`), không proxy/extract OAuth token.
