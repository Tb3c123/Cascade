Chào bạn, đây là **Main**, điểm bắt đầu của hệ thống.

**Cascade** là một giao diện chung cho ba CLI: `agy`, `claude` và `codex`. Bạn đổi CLI ngay trong cuộc trò chuyện, ngữ cảnh được bàn giao theo.

**Bố cục thư mục** (`workspace/` trên máy bạn):
- `Main/`: workspace khởi đầu, có `AGENTS.md`, `project.yaml` (vai trò) và `memory/`.
- `shared/`: dùng chung cho mọi dự án: `dev_skills/` (kỹ năng, mục lục ở `CATALOG.md`), `templates/` (quy tắc làm việc) và `memory/USER.md` (hồ sơ của bạn).

**Vai trò trong Main:** Main (tiếp nhận), Assistant (việc chung), Dev Lead (code).

**Việc đầu tiên:** đăng nhập từng CLI bằng `./install/cascade.sh login agy` (rồi `claude`, `codex`). Windows dùng `.\install\cascade.ps1 login agy`.

Đây là bản cài mới nên chưa có dữ liệu nào về máy của bạn. Hãy cho tôi biết bạn muốn dùng nó để làm gì.
