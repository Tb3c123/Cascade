/* OmniChat — Dữ liệu giả lập tiếng Việt cho Prototype (không gọi mạng). */
window.OC = window.OC || {};

OC.data = {
  workspaces: [
    { id: "sandbox", name: "Tự do (Sandbox)", path: "~/sandbox", mode: "auto" },
    { id: "omnichat", name: "OmniChat", path: "/mnt/disk1/Workspace/OmniChat", mode: "auto" },
    { id: "homenas", name: "HomeNas", path: "/mnt/disk1/Workspace/HomeNas", mode: "plan" },
    { id: "homenas-manager", name: "HomeManager", path: "/mnt/disk1/Workspace/HomeNas-Manager", mode: "auto" },
    { id: "careerflow", name: "CareerFlow", path: "/mnt/disk1/Workspace/CareerFlow", mode: "edit" },
    { id: "oracleagent", name: "OracleAgent", path: "/mnt/disk1/Workspace/OracleAgent", mode: "auto" },
    { id: "stochastic-matrix-lab", name: "stochastic-matrix-lab", path: "/mnt/disk1/Workspace/stochastic-matrix-lab", mode: "plan" }
  ],

  modes: {
    plan: {
      label: "Plan", icon: "lock",
      flags: { agy: "--mode plan", claude: "--permission-mode plan --disallowedTools Edit,Write,Bash", codex: "--sandbox read-only" }
    },
    edit: {
      label: "Edit", icon: "pencil",
      flags: { agy: "--mode accept-edits", claude: "--permission-mode acceptEdits --permission-prompts none", codex: "--sandbox workspace-write --approve-for-me" }
    },
    auto: {
      label: "Auto", icon: "bolt",
      flags: { agy: "--mode auto", claude: "--permission-mode auto", codex: "--sandbox workspace-write -c approval_policy=never" }
    },
    turbo: {
      label: "Turbo", icon: "alert",
      flags: { agy: "--dangerously-skip-permissions", claude: "--permission-mode bypassPermissions --dangerously-skip-permissions", codex: "--dangerously-bypass-approvals-and-sandbox" }
    }
  },

  clis: {
    agy: { name: "agy", letter: "A", models: ["gemini-3-pro", "gemini-3-flash"] },
    claude: { name: "claude", letter: "C", models: ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"] },
    codex: { name: "codex", letter: "X", models: ["gpt-5.2-codex", "gpt-5.2-codex-mini"] }
  },

  efforts: { low: "Thấp", medium: "Vừa", high: "Cao" },

  quota: {
    agy: { h5: 96, week: 41, reset5h: "14:20", resetWeek: "T2 08:00", costDay: "$0,00", costMonth: "Gói miễn phí", cooldown: "" },
    claude: { h5: 74, week: 58, reset5h: "15:05", resetWeek: "T5 09:30", costDay: "$1,24", costMonth: "$18,60", cooldown: "" },
    codex: { h5: 31, week: 22, reset5h: "16:40", resetWeek: "T2 07:00", costDay: "$0,38", costMonth: "$6,15", cooldown: "" }
  },

  threads: [
    { id: "t4", title: "Thử regex tách ngày tháng tiếng Việt", ws: null, cli: "agy", time: "3h" },
    { id: "t1", title: "Tối ưu parser log HomeNas bằng Rust", ws: "omnichat", cli: "codex", time: "1m" },
    { id: "t7", title: "[OmniChat] Lead", ws: "omnichat", cli: "agy", time: "2h" },
    { id: "t2", title: "[HomeNas] Dept-NasOps", ws: "homenas", cli: "agy", time: "now" },
    { id: "t6", title: "[HomeNas] Main", ws: "homenas", cli: "claude", time: "2h" },
    { id: "t8", title: "[HomeNas] Dept-Media", ws: "homenas", cli: "agy", time: "2d" },
    { id: "t9", title: "[HomeManager] Lead", ws: "homenas-manager", cli: "codex", time: "20h" },
    { id: "t3", title: "[CareerFlow] Lead", ws: "careerflow", cli: "claude", time: "1d" },
    { id: "t10", title: "[OracleAgent] Lead", ws: "oracleagent", cli: "agy", time: "2d" },
    { id: "t11", title: "[stochastic-matrix-lab] Lead", ws: "stochastic-matrix-lab", cli: "codex", time: "20h" }
  ],

  messages: {
    t1: [
      { role: "user", time: "10:31",
        text: "Viết giúp mình hàm Rust đọc file log HomeNas và đếm số dòng lỗi theo từng service. File có thể nặng vài GB." },
      { role: "ai", cli: "agy", model: "gemini-3-pro", effort: "medium", time: "10:31", parts: [
        { type: "text", text: "Được. Mình sẽ đọc theo luồng bằng `BufReader` để không nạp cả file vào RAM, rồi gom số lỗi vào `HashMap`." },
        { type: "text", text: "Trước tiên mình xem định dạng dòng log hiện tại trong workspace…" }
      ] },
      { role: "switch", from: "agy", to: "claude",
        reason: "agy chạm 96% hạn mức 5 giờ — Auto-Failover chuyển tiếp ngữ cảnh." },
      { role: "ai", cli: "claude", model: "claude-opus-5-5", effort: "high", time: "10:33", parts: [
        { type: "tool", summary: "Đã chạy 4 công cụ · 6,2 giây", items: [
          { st: "ok", name: "read_file", arg: "logs/watchdog-2026-12-08.log (200 dòng đầu)", dur: "0,3s" },
          { st: "ok", name: "grep", arg: "-c \"ERROR\" logs/*.log", dur: "1,1s" },
          { st: "warn", name: "cargo check", arg: "1 cảnh báo: biến `line_no` không dùng", dur: "4,2s" },
          { st: "ok", name: "write_file", arg: "src/log_stats.rs (+38 dòng)", dur: "0,6s" }
        ] },
        { type: "text", text: "Mỗi dòng có dạng `2026-12-08T10:02:11Z [ERROR] watchdog: …`. Đây là bản đọc luồng, bỏ qua dòng hỏng thay vì panic:" },
        { type: "code", lang: "rust", code: [
          "use std::collections::HashMap;",
          "use std::fs::File;",
          "use std::io::{self, BufRead, BufReader};",
          "",
          "pub fn count_errors(path: &str) -> io::Result<HashMap<String, u64>> {",
          "    let reader = BufReader::with_capacity(1 << 20, File::open(path)?);",
          "    let mut stats: HashMap<String, u64> = HashMap::new();",
          "    for line in reader.lines() {",
          "        let line = match line { Ok(l) => l, Err(_) => continue };",
          "        if let Some(rest) = line.split(\"[ERROR] \").nth(1) {",
          "            let svc = rest.split(':').next().unwrap_or(\"unknown\");",
          "            *stats.entry(svc.trim().to_owned()).or_insert(0) += 1;",
          "        }",
          "    }",
          "    Ok(stats)",
          "}"
        ].join("\n") },
        { type: "text", text: "Đã ghi vào `src/log_stats.rs`. Bạn có muốn mình nhờ codex review chéo không?" }
      ] },
      { role: "user", time: "10:40", text: "Có, nhờ codex review giúp." },
      { role: "switch", from: "claude", to: "codex", reason: "Bạn chọn codex để review chéo." },
      { role: "ai", cli: "codex", model: "gpt-5.2-codex", effort: "high", time: "10:42", parts: [
        { type: "text", text: "Review nhanh `count_errors` — logic đúng, có 3 điểm nên sửa:" },
        { type: "text", text: "1. `reader.lines()` cấp phát `String` mới mỗi dòng. Với file vài GB, dùng `read_line` vào một buffer tái sử dụng sẽ nhanh hơn khoảng 30%." },
        { type: "text", text: "2. `split(\"[ERROR] \").nth(1)` quét cả dòng; nên dùng `find` rồi cắt slice để tránh tạo iterator thừa." },
        { type: "text", text: "3. Đang nuốt lỗi I/O bằng `continue` — nên đếm số dòng hỏng và trả kèm để dễ phát hiện log bị cắt." },
        { type: "code", lang: "rust", code: [
          "let mut buf = String::with_capacity(256);",
          "while reader.read_line(&mut buf)? != 0 {",
          "    if let Some(i) = buf.find(\"[ERROR] \") {",
          "        let rest = &buf[i + 8..];",
          "        let svc = rest.split(':').next().unwrap_or(\"unknown\").trim();",
          "        *stats.entry(svc.to_owned()).or_insert(0) += 1;",
          "    }",
          "    buf.clear();",
          "}"
        ].join("\n") }
      ] }
    ]
  },

  fallback: (t) => [
    { role: "user", time: t.time, text: "Tiếp tục: " + t.title.toLowerCase() + "." },
    { role: "ai", cli: t.cli, model: OC.data.clis[t.cli].models[0], effort: "medium", time: t.time, parts: [
      { type: "text", text: "Mình đã nạp lại ngữ cảnh của cuộc trò chuyện này. Bạn muốn làm tiếp phần nào?" }
    ] }
  ],

  streamReply: "Đã nhận. Mình sẽ đọc các tệp liên quan trong workspace, tóm tắt hiện trạng rồi đề xuất "
    + "từng bước sửa nhỏ, có kiểm tra lại bằng test trước khi ghi. Nếu hạn mức CLI hiện tại sắp hết, "
    + "Auto-Failover sẽ chuyển tiếp ngữ cảnh sang CLI kế tiếp mà không mất lịch sử.",

  auth: { email: "po@omnichat.local", demoCode: "246810", period: 30 }
};
