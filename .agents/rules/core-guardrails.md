# Core Guardrails (3-CLI Shared)

- Dòng 1 mỗi lượt BẮT BUỘC đứng riêng: `🎭 Role: <role> (<project>) | 🧩 Skills: <skill | none>` rồi xuống 1 dòng trống.
- Mọi file code/docs/test/script `<= 150` dòng (chống lách `;`).
- Lazy-Load 107 skills qua `/mnt/disk1/Workspace/shared/dev_skills/CATALOG.md` (chỉ mở 1-2 skill cần dùng).
- **Triage Gate (`.agents/workflows/triage.md`):** Dự án/tính năng mới phải chốt `.ai/ASSESS.md` (`GO`) trước `.ai/PLAN.md`; sửa lỗi phải tái hiện trước và chốt `VERIFIED|PARTIAL|FAILED`.
- **HTML Artifact:** Plan/Report mặc định xuất HTML tự chứa tại `.ai/PLAN.html`, `.ai/REPORT.html`, `.ai/artifacts/*.html` (không Markdown) và nhắc đường dẫn trong chat để Cascade tự mở ở tab phải.
- Phân công 3-CLI: `agy`=Plan/UI (`.ai/PLAN.html`), `claude`=Core Code, `codex`=Review (`git diff <= 250` dòng → `.ai/REVIEW.md`, cấm đọc full repo).
- Luôn cập nhật cột & comment `<= 5` dòng lên Kanboard (`--author dept-dev`) khi bắt đầu, sửa đổi hoặc xong task.
- **Memory 3-CLI (`memory_manager`):** Đọc `USER.md` + `./memory/*/MEMORY.md` (hoặc `./memory/MEMORY.md`). CẤM dùng auto-memory riêng (`~/.claude/...`); khi nhớ quy tắc mới BẮT BUỘC gọi `python3 /mnt/disk1/Workspace/shared/tools/memory_manager/cli.py add --dept <dept|slug> --fact "..."` và in badge `💾 Memory [...]`.
- **Cascade-Aware:** Khi có `CASCADE_INTERNAL_URL`, ưu tiên MCP `delegate_to_cli` (hoặc `cli_dispatch`) để stream `SubAgentCard`; cấm tự spawn `agy -p` tạo conversation mồ côi.
- Đẩy cache test/lint/build vào `/tmp` (`PYTHONDONTWRITEBYTECODE=1`, `/tmp/.ruff_cache`, `/tmp/.pytest_cache`).
- Tuân thủ ToS Multi-CLI: chỉ gọi binary chính chủ (`agy`, `claude`, `codex`), không proxy/extract OAuth token.
