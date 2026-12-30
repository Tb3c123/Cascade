//! Khối `[Cascade Context]`: phần tĩnh mô tả phiên. claude nhận qua system prompt, agy và codex qua tin nhắn.

use crate::config::AppConfig;
use crate::db::thread_repo::ThreadRow;
use crate::skills::{self, active, store};
use std::path::Path;

pub const START: &str = "[Cascade Context]";
pub const END: &str = "[/Cascade Context]";

// Câu cũ chỉ kể "điều tra, đề xuất" nên việc code xong bị coi là trả lời thường: nói rõ khi nào bắt buộc có báo cáo.
pub const HTML_HINT: &str = "\nXong việc có sửa mã, phát hành, điều tra hoặc sự cố thì viết báo cáo .ai/REPORT-<việc>.html (kế hoạch: .ai/PLAN-<việc>.html) theo kỹ năng html-report TRƯỚC khi trả lời, rồi chỉ tóm tắt và nhắc đường dẫn trong chat. Chỉ hỏi đáp ngắn mới trả lời thẳng bằng chữ.";
pub const ORCH_HINT: &str = "\nĐiều phối (bắt buộc):\
\n- Việc nhỏ (<=3 tệp mã, hỏi đáp, tra cứu): tự làm.\
\n- Từ 4 tệp mã hoặc >=2 mảng (vd: backend+frontend, mã+QA/docs): BẮT BUỘC giao ít nhất 1 mảng qua MCP tool delegate_to_cli TRƯỚC khi sửa file (cli=\"auto\"|\"claude\"|\"codex\", tier=light|balanced|deep|orchestrator, task_group=architecture|backend|frontend|qa|review|docs). get_cli_budget chỉ để chọn CLI, gọi nó chưa phải là đã giao.\
\n- Giao song song (vd BE + FE): gọi delegate_to_cli(wait=false, scope=[\"backend/\"]) rồi delegate_to_cli(wait=false, scope=[\"frontend/\"]), sau đó BẮT BUỘC wait_delegate(job_ids=[...]) tới khi đủ mọi job trước khi kết thúc lượt (hết lượt sẽ hủy worker con). scope=[] là chỉ đọc. Worker không tự commit; bạn kiểm rồi mới commit.\
\n- Nếu không giao, ghi 1 dòng `Tự làm vì: …`.\
\n- Việc cần cả Dev và QC, hoặc PO yêu cầu: factory_propose(title, goal, milestones=[{id,title,stage,acceptance}]) rồi kết thúc lượt chờ PO duyệt. Duyệt xong làm tuần tự từng mốc: giao bằng delegate_to_cli (role lấy từ crew_roles), đạt acceptance thì factory_milestone(milestone_id, \"done\", summary) rồi mới sang mốc sau.\
\n- QC phải là worker độc lập (dev-qa-tester, quyền verify), xong BẮT BUỘC factory_step(step_id, status, defects, summary). Hết lỗi thì factory_gate(pre_commit) và dừng, không tự commit.\
\n- PO bấm Chốt & Deliver: chạy các vai tầng deliver theo Cài đặt, commit, push, giao deploy, đánh dấu mốc deliver rồi factory_gate(done).\n- Ngoại lệ: nếu chính bạn đang nhận việc được giao (tin nhắn mở đầu [Dispatch → …]) thì tự làm, không giao tiếp.";
/// Phòng Trao đổi: không chạy dây chuyền tại chỗ, việc lớn thì đề xuất để PO chuyển sang Factory.
pub const CHAT_HINT: &str = "\nPhòng Trao đổi (bắt buộc):\
\n- Ở đây để hỏi đáp, /grill-me, chốt ý, sửa việc nhỏ (<=3 tệp mã) hoặc giao SubAgent nhẹ qua MCP tool delegate_to_cli (wait=false thì wait_delegate đủ mọi job trước khi hết lượt; worker không tự commit).\
\n- Việc lớn, cần cả Dev và QC, hoặc PO yêu cầu: gọi factory_propose(title, goal, milestones=[{id,title,stage,acceptance}]) rồi kết thúc lượt để PO bấm Duyệt & chuyển sang Factory. Không tự triển khai tại phòng này.\
\n- Chỉ khi factory_status cho thấy chính chat này có dây chuyền đã duyệt đang chạy (phiên tạo từ bản cũ): làm tiếp từng mốc (factory_milestone), QC độc lập quyền verify (factory_step), factory_gate(pre_commit) rồi chờ PO Chốt & Deliver.\
\n- Ngoại lệ: nếu chính bạn đang nhận việc được giao (tin nhắn mở đầu [Dispatch → …]) thì tự làm, không giao tiếp.";
pub const UI_GATE_HINT: &str = "\nCổng giao diện (khi làm UI mới/sửa giao diện): TRƯỚC khi viết mã UI, bắt buộc tạo mockup/màn hình mẫu (ưu tiên MCP stitch nếu có hoặc prototype HTML trực quan) gắn vào .ai/PLAN-<việc>.html để PO duyệt giao diện trước. SAU khi xong UI, bắt buộc chụp ảnh thực tế các kích thước chính (Playwright: Desktop/Mobile hoặc TV nếu là app TV) nhúng vào .ai/REPORT-<việc>.html trước khi báo hoàn thành.";
pub const SCHEDULE_HINT: &str = "\nKhi người dùng yêu cầu đặt lịch định kỳ hoặc hẹn giờ, dùng MCP tool schedule_create/schedule_list/schedule_manage (timer nội bộ của CLI mất khi lượt kết thúc); tin mở đầu [Lịch chạy: …] là lịch đang chạy, cứ làm việc, không đặt lịch lại.";
pub const ROLE_HINT: &str = "\nĐầu câu trả lời cuối, luôn in riêng 1 dòng rồi xuống dòng trống: 🎭 Role: <role> (<project>).";

pub fn build(thread: &ThreadRow, config: &AppConfig, cli: &str) -> String {
    let ws = thread.workspace_id.as_deref().unwrap_or("sandbox");
    let custom = store::load(config);
    let managed = skills::effective_skills(config);
    let paths: Vec<String> = thread.skills.iter().filter(|_| !thread.is_remote_run)
        .filter_map(|s| skills::resolve(config, &managed, cli, s)).collect();
    let skills = if paths.is_empty() { "none".to_string() } else { paths.join(", ") };
    let delegate_hint = format!(
        "\nĐang chạy trong Cascade UI (thread {}). Khi cần chia việc/review cho claude hoặc codex, gọi MCP tool delegate_to_cli để stream SubAgentCard & ThinkingBox lên UI (nếu trả DELEGATE_RUNNING job_id=..., gọi wait_delegate để chờ tiếp trong cùng lượt, không dùng schedule báo chờ). Khi cần hỏi người dùng (như /grill-me), KHÔNG dùng ask_question/AskUserQuestion nội bộ (trả rỗng ở headless); hãy gọi MCP tool cascade_ask_question (hoặc xuất [CASCADE_QUESTION]{{\"id\":\"q1\",\"questions\":[...]}}[/CASCADE_QUESTION]) rồi kết thúc lượt chờ trả lời.",
        thread.id
    );
    let orch_hint = match (thread.workspace_id.is_some(), thread.workflow.as_str()) {
        (false, _) => "",
        (true, "factory") => ORCH_HINT,
        (true, _) => CHAT_HINT,
    };
    let ui_hint = if thread.workspace_id.is_some() { UI_GATE_HINT } else { "" };
    let mut out = format!(
        "{START}\nWorkspace: {ws} | Role: {} | Mode: {}\n\
         Tuân thủ AGENTS.md trong workspace. Skills (lazy-load nếu cần): {skills}{delegate_hint}{orch_hint}{ui_hint}{SCHEDULE_HINT}{ROLE_HINT}{}",
        thread.agent_role, thread.execution_mode, if thread.workspace_id.is_some() { HTML_HINT } else { "" }
    );
    let has_agents = thread.workspace_path.as_deref().is_some_and(|p| Path::new(p).join("AGENTS.md").is_file());
    let rules = config.shared_dir.join("templates/DEV_TEAM_RULES.md");
    if !has_agents && !thread.is_remote_run && thread.workspace_id.is_some() && rules.is_file() {
        out.push_str(&format!("\nWorkspace này chưa có AGENTS.md; quy tắc chung: {}", rules.display()));
    }
    if custom.index_hint && !thread.is_remote_run && active::has_enabled(config, cli) {
        out.push_str(&format!("\nSkill tùy chỉnh đang bật (lazy-load nếu cần): {}", active::index(config, cli).display()));
    }
    let dir = config.data_dir.join("workspaces").join(ws);
    for name in ["context.md", "checkpoint.md"] {
        let path = dir.join(name);
        if path.is_file() && !thread.is_remote_run { out.push_str(&format!("\nWorkspace context: {}", path.display())); }
    }
    format!("{out}\n{END}")
}

/// Tách khối ngữ cảnh đứng đầu prompt: `(khối, phần còn lại)`.
pub fn split(prompt: &str) -> (Option<&str>, &str) {
    if !prompt.starts_with(START) { return (None, prompt); }
    match prompt.find(END) {
        Some(at) => (Some(&prompt[..at + END.len()]), prompt[at + END.len()..].trim_start()),
        None => (None, prompt),
    }
}
