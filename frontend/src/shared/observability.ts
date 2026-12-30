// Kiểu và luật thuần cho đồng hồ Agent, cảnh báo treo và chip Skill (hợp đồng API 0.46.0).
export interface RunInfo {
  run_id: string;
  started_at: number;
  step?: string | null;
  step_started_at?: number | null;
  last_event_at: number;
  waiting_workers?: boolean;
}
export interface WorkerTiming {
  queued?: boolean;
  started_at?: number | null;
  ended_at?: number | null;
  step?: string | null;
  step_started_at?: number | null;
  last_event_at?: number | null;
}
export interface MessageSkill {
  slug: string;
  source: "kit" | "workspace" | "plugin" | "custom";
  plugin_id?: string | null;
  kind: "read" | "assigned";
  worker_id?: string | null;
  at: number;
}
export type SseSkillEvent = MessageSkill & { message_id: string };

/** Một bước hoặc khoảng im lặng dài hơn mức này thì coi là có thể treo. */
export const STALL_SECS = 600;

let offset = 0;
/** Ghi độ lệch giữa giờ máy chủ và giờ trình duyệt (giây). */
export function syncServerClock(server?: number | null, local = Date.now() / 1000) {
  if (typeof server === "number" && server > 0) offset = server - local;
}
export const serverNow = (local = Date.now() / 1000) => Math.floor(local + offset);

export const elapsedSecs = (from: number, to: number) => Math.max(0, Math.floor(to - from));

/** `mm:ss`; phút được phép vượt 59. */
export function formatClock(secs: number) {
  const s = Math.max(0, Math.floor(secs));
  return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
}

/** Lead đang chờ worker hoặc worker đang xếp hàng thì im lặng là bình thường. */
export function isStalled(t: WorkerTiming & { waiting_workers?: boolean }, now: number) {
  if (t.waiting_workers || t.queued) return false;
  if (t.step && t.step_started_at && now - t.step_started_at >= STALL_SECS) return true;
  return !!t.last_event_at && now - t.last_event_at >= STALL_SECS;
}

/** Danh sách hội thoại (poll) cho bước mới nhất; luồng SSE cho mốc hoạt động mới nhất. */
export function mergeRunInfo(listed?: RunInfo | null, streamed?: RunInfo | null): RunInfo | null {
  if (!streamed) return listed ?? null;
  if (!listed || listed.run_id !== streamed.run_id) return streamed;
  return { ...listed, last_event_at: Math.max(listed.last_event_at, streamed.last_event_at) };
}
