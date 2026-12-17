# Quy trình 3 CLI (`agy`, `claude`, `codex`)

| Giai đoạn | CLI gợi ý | Việc |
| :--- | :--- | :--- |
| Plan | `agy` | Đọc cả repo, viết kế hoạch `.ai/PLAN.md` (tối đa 150 dòng). |
| Code | `claude` | Đọc kế hoạch, viết code, chạy lint và test. |
| Review | `codex` | Chỉ nhận `git diff` (tối đa 250 dòng) và kế hoạch; ghi `.ai/REVIEW.md`. |
| Xong | `claude` hoặc `agy` | Sửa theo review, xóa `.ai/`, chuẩn bị commit. |

Chạy song song thì chia rõ tệp mỗi bên sở hữu, hoặc dùng `git worktree`.
