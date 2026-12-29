// Hàm thuần cho Teams AI 2 tầng: 6 trạng thái hiển thị, nhãn Presence và chính sách AI.
import type { TeamIssueRun } from "../../api/roomIssues";
import type { RoomMember, RoomSnapshot } from "../../api/rooms";

export type AiState = "queued" | "waiting_approval" | "paused_waiting_human" | "working" | "done" | "stopped";

export const AI_STATE_LABEL: Record<AiState, string> = {
  queued: "Đang xếp hàng",
  waiting_approval: "Chờ chủ máy duyệt",
  paused_waiting_human: "Kế hoạch chờ duyệt",
  working: "AI đang làm",
  done: "Đã xong",
  stopped: "Đã dừng",
};

const RUN_STATE: Record<TeamIssueRun["status"], AiState> = { queued: "queued", running: "working", completed: "done", failed: "stopped", cancelled: "stopped" };

/** Suy trạng thái từ `ping_status` + `hold` của tin, hoặc từ `status` của lượt chạy Issue. */
export function aiState({ ping_status, hold, run }: { ping_status?: string; hold?: string | null; run?: TeamIssueRun["status"] }): AiState | null {
  if (run) return RUN_STATE[run] ?? null;
  if (ping_status === "replied") return "done";
  // Đang làm thắng `hold` cũ: lượt vừa được duyệt chạy tiếp.
  if (ping_status === "working") return "working";
  if (hold === "stopped") return "stopped";
  if (hold === "plan_ready" || hold === "limit") return "paused_waiting_human";
  if (ping_status === "sent") return "queued";
  return ping_status === "acked" ? "waiting_approval" : null;
}

const PRESENCE_LABEL = { online: "Trực tuyến", away: "Vắng mặt", busy: "Bận", offline: "Ngoại tuyến" };

/** Máy chưa gửi nhịp tim (0.41) thì theo danh sách đang nối WebSocket, vốn đổi realtime. */
export function memberStatus(m: RoomMember, online: string[]): keyof typeof PRESENCE_LABEL {
  if (m.status && m.runtime_seen_at != null) return m.status;
  return online.includes(m.id) ? (m.presence ?? "online") : "offline";
}

export const presenceLabel = (m: RoomMember, online: string[]) => PRESENCE_LABEL[memberStatus(m, online)];

/** Chỉ tự lập kế hoạch khi vừa bật `away_plan` vừa đang vắng; thiếu `ai_mode` (0.41) là duyệt tay. */
export function aiPolicyLabel(m: Pick<RoomMember, "ai_mode" | "presence">): string {
  if (m.ai_mode === "paused") return "AI tạm dừng — sẽ nằm chờ duyệt";
  return m.ai_mode === "away_plan" && m.presence === "away" ? "Vắng mặt · Tự lập kế hoạch" : "Duyệt tay";
}

/** Phòng đang dừng AI thì mọi máy hiện như tạm dừng trong ô soạn và danh sách. */
export const composerMembers = (snap: RoomSnapshot): RoomMember[] =>
  snap.room.ai_halted_at ? snap.members.map((m) => ({ ...m, ai_mode: "paused" as const })) : snap.members;

/** Hợp nhất mã phiên & `plan_hash` từ `/api/rooms/local/plans` với dữ liệu tin (dùng cho cả Host và Member). */
export function resolvePlanRef(
  items: { msg_id: string; thread_id?: string | null; plan_thread_id?: string | null; plan_hash?: string | null }[],
  message: { id: string; plan_thread_id?: string | null; plan_hash?: string | null },
) {
  const local = items.find((p) => p.msg_id === message.id);
  return {
    planThread: local?.thread_id || local?.plan_thread_id || message.plan_thread_id || "",
    hash: local?.plan_hash || message.plan_hash || "",
  };
}
