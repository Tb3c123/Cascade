import type { SseWorkerEvent, WorkerRunEntry } from "../api/types";
import { serverNow } from "../shared/observability";

const W_TAG = /\[CASCADE_WORKERS\]([\s\S]*?)\[\/CASCADE_WORKERS\]/g;

export function extractWorkers(content: string) {
  const workers: WorkerRunEntry[] = [];
  const clean = content.replace(W_TAG, (_, json: string) => {
    try {
      const parsed: unknown = JSON.parse(json);
      if (Array.isArray(parsed)) {
        workers.push(
          ...parsed.filter(
            (w): w is WorkerRunEntry =>
              w &&
              typeof w.worker_id === "string" &&
              typeof w.role === "string" &&
              (w.cli === "agy" || w.cli === "claude" || w.cli === "codex") &&
              (w.status === "running" || w.status === "done" || w.status === "error" || w.status === "cancelled") &&
              typeof w.thinking === "string" &&
              typeof w.text === "string" &&
              (w.prompt == null || typeof w.prompt === "string") &&
              (w.model == null || typeof w.model === "string"),
          ),
        );
      }
    } catch {
      // Hide invalid metadata while preserving the message body.
    }
    return "";
  });
  return { clean, workers };
}

/** `live = false` khi đang phát lại bộ đệm: không tự đóng dấu giờ hiện tại. */
export function updateWorkers(byMessage: Record<string, WorkerRunEntry[]>, event: SseWorkerEvent, live = true) {
  const { message_id, worker_id, cli, role, phase, text = "" } = event;
  const workers = [...(byMessage[message_id] ?? [])];
  const index = workers.findIndex((worker) => worker.worker_id === worker_id);
  const previous = workers[index];
  const ended = phase === "done" || phase === "error" || phase === "cancelled";
  const now = live ? serverNow() : undefined;
  workers[index < 0 ? workers.length : index] = {
    worker_id,
    cli,
    queued: event.queued ?? (phase === "token" || phase === "thinking" || ended ? false : previous?.queued),
    started_at: event.started_at ?? previous?.started_at,
    ended_at: event.ended_at ?? previous?.ended_at ?? (ended ? now : undefined),
    step: event.step === undefined ? previous?.step : event.step,
    step_started_at: event.step_started_at === undefined ? previous?.step_started_at : event.step_started_at,
    last_event_at: event.last_event_at ?? now ?? previous?.last_event_at,
    role,
    model: event.model || previous?.model,
    prompt: phase === "started" && text ? text : previous?.prompt,
    status: phase === "done" || phase === "error" || phase === "cancelled" ? phase : (previous?.status ?? "running"),
    thinking: (previous?.thinking ?? "") + (phase === "thinking" ? text : ""),
    text: (previous?.text ?? "") + (phase === "token" || phase === "error" ? text : ""),
  };
  return { ...byMessage, [message_id]: workers };
}

/** `run_snapshot` chỉ cấp siêu dữ liệu: chữ được dựng lại từ luồng phát lại, lấy cả hai sẽ bị lặp. */
export function applySnapshotWorkers(byMessage: Record<string, WorkerRunEntry[]>, messageId: string, snapshot?: WorkerRunEntry[]) {
  if (!snapshot?.length) return byMessage;
  const workers = new Map((byMessage[messageId] ?? []).map((w) => [w.worker_id, w]));
  for (const next of snapshot) {
    const old = workers.get(next.worker_id);
    workers.set(next.worker_id, { ...old, ...next, thinking: old?.thinking ?? "", text: old?.text ?? "" });
  }
  return { ...byMessage, [messageId]: [...workers.values()] };
}

/** Người dùng bấm Dừng: đánh dấu ngay các worker còn chạy của tin nhắn, không chờ máy chủ. */
export function cancelWorkers(byMessage: Record<string, WorkerRunEntry[]>, messageId: string) {
  const workers = byMessage[messageId];
  if (!workers) return byMessage;
  return { ...byMessage, [messageId]: workers.map((w) => (w.status === "running" ? { ...w, status: "cancelled" as const } : w)) };
}

const LIVE_STATUS = new Set(["pending", "streaming", "running"]);

/** Tin cha đã kết thúc thì không còn worker nào chạy: hiện `running` thành `cancelled`. */
export function normalizeSettledWorkers(workers: WorkerRunEntry[], status: string, streaming = false) {
  if (streaming || LIVE_STATUS.has(status)) return workers;
  return workers.map((w) => (w.status === "running" ? { ...w, status: "cancelled" as const } : w));
}
