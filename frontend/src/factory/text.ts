import type { FactorySnapshot, FactoryStage, FactoryStepStatus } from "./types";
import type { RoundInfo } from "./model";

const stage: Record<FactoryStage, string> = { plan: "Kế hoạch", dev: "Dev", qc: "QC", deliver: "Bàn giao" };
const status: Record<FactoryStepStatus, string> = {
  pending: "Chưa chạy", running: "Đang chạy", done: "Xong", failed: "Có lỗi", interrupted: "Bị ngắt", cancelled: "Đã hủy",
};
const icon: Record<FactoryStepStatus, string> = { pending: "○", running: "●", done: "✓", failed: "✕", interrupted: "‖", cancelled: "⊘" };
const permission: Record<string, string> = { read_only: "Chỉ đọc", read: "Chỉ đọc", verify: "Verify", write: "Ghi mã", workspace_write: "Ghi mã" };

export const fx = {
  dock: "Dây chuyền Software Factory", stage, status, icon,
  permission: (p: string) => permission[p] ?? p,
  expand: "Mở rộng", collapse: "Thu gọn", history: "Lịch sử", hide: "Ẩn", stop: "Dừng", stopAll: "Dừng dây chuyền",
  stopOne: "Dừng riêng", stopping: "Đang dừng…", close: "Đóng ngăn soi trạm",
  time: "Thời gian", qcRound: "Vòng QC", workers: "Worker sống", openDefects: "Lỗi mở",
  rounds: "Chọn vòng", stations: "Sơ đồ bốn trạm",
  returned: (n: number) => `↩ Trả ${n} lỗi về Dev sửa`,
  inspector: (s: FactoryStage) => `Soi trạm: ${stage[s]}`,
  noSteps: "Trạm này chưa có bước nào trong vòng đang chọn.",
  step: "Bước đang chạy", starting: "Đang khởi động",
  evidence: "Xem chứng cứ", evidenceLoading: "Đang tải chứng cứ…", evidenceFailed: "Không tải được chứng cứ.",
  selfReported: "QC tự báo", evidenceTag: "Chứng cứ",
  approveNote: "Kế hoạch chờ bạn duyệt. Duyệt một lần, Dev ↔ QC tự chạy.",
  approve: "Duyệt & chạy", cancel: "Hủy", resume: "Chạy tiếp",
  resumeNote: "Đã duyệt nhưng chưa gửi được tin để chạy tiếp.",
  limitNote: (n: number) => `QC vẫn trượt sau ${n} vòng. Mã đang sửa được giữ nguyên.`,
  extend: "Thêm 1 vòng", accept: "Nhận kèm lỗi", abort: "Bỏ",
  commitNote: "QC xong. Xem lại thay đổi trước khi commit và triển khai.", done: "Xác nhận hoàn tất",
  continueText: "Tiếp tục triển khai theo kế hoạch đã duyệt.",
  actionFailed: "Không thực hiện được. Hãy thử lại.",
  loadFailed: "Không tải được trạng thái dây chuyền.", retry: "Thử lại",
  roundTab: (r: RoundInfo) => {
    const label = { running: r.stage === "qc" ? "Đang kiểm ●" : "Đang làm ●", defects: `${r.defects} lỗi ✕`, passed: "Đạt ✓", stopped: "Đã dừng ‖", pending: "Chờ ○" };
    return `Vòng ${r.round} · ${label[r.state]}`;
  },
  headline: (f: FactorySnapshot, rounds: RoundInfo[]) => {
    if (f.status === "done") return `Hoàn tất · ${rounds.length} vòng`;
    if (f.status === "cancelled") return `Đã hủy · ${rounds.length} vòng`;
    if (f.gate === "plan_approval") return "Chờ duyệt kế hoạch";
    if (f.gate === "round_limit") return `Trượt ${f.max_rounds} vòng · chờ bạn quyết`;
    if (f.gate === "pre_commit") return "Chờ xác nhận bàn giao";
    const running = f.steps.find((s) => s.status === "running");
    const doing = { plan: "Đang lập kế hoạch", dev: "Dev đang làm", qc: "QC đang kiểm", deliver: "Đang bàn giao" };
    return `Vòng ${Math.max(1, f.round)}/${f.max_rounds} · ${running ? doing[running.stage] : "Đang điều phối"}`;
  },
};
