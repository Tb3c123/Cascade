import type { FactorySnapshot } from "../factory/types";
import type { RunInfo, SseSkillEvent } from "../shared/observability";
import type { SseHandlers, WorkerRunEntry } from "./types";

export interface LiveHandlers {
  onRunSnapshot?: (e: { server_now: number; run_info?: RunInfo | null; workers?: WorkerRunEntry[]; factory?: FactorySnapshot | null }) => void;
  onFactory?: (e: FactorySnapshot) => void;
  onSkill?: (e: SseSkillEvent) => void;
}

export interface StreamHandle {
  close: () => void;
}

function safeJson<T>(raw: string): T | null {
  try {
    return JSON.parse(raw) as T;
  } catch {
    return null;
  }
}

// Mở SSE theo run_id. `done`/`error` do server gửi sẽ tự đóng kết nối (không auto-reconnect).
export function openThreadStream(threadId: string, runId: string, h: SseHandlers & LiveHandlers): StreamHandle {
  const url = `/api/threads/${encodeURIComponent(threadId)}/stream?run_id=${encodeURIComponent(runId)}`;
  const es = new EventSource(url, { withCredentials: true });
  let closed = false;
  const close = () => {
    if (closed) return;
    closed = true;
    es.close();
  };
  const on = <T>(name: string, cb: ((e: T) => void) | undefined, terminal = false) => {
    es.addEventListener(name, (ev) => {
      const data = safeJson<T>((ev as MessageEvent<string>).data);
      if (data !== null) cb?.(data);
      if (terminal) close();
    });
  };
  on("run_snapshot", h.onRunSnapshot);
  on("skill_used", h.onSkill);
  on("factory", h.onFactory);
  on("token", h.onToken);
  on("thinking", h.onThinking);
  on("tool", h.onTool);
  on("worker", h.onWorker);
  on("question", h.onQuestion);
  on("handoff", h.onHandoff);
  on("failover", h.onFailover);
  on("usage", h.onUsage);
  on("done", h.onDone, true);
  // Sự kiện `error` có tên do server gửi (có data) khác với lỗi kết nối gốc của EventSource.
  es.addEventListener("error", (ev) => {
    const data = (ev as MessageEvent<string | undefined>).data;
    const parsed = typeof data === "string" ? safeJson<Parameters<NonNullable<SseHandlers["onError"]>>[0]>(data) : null;
    if (parsed) {
      h.onError?.(parsed);
      close();
      return;
    }
    if (closed) return;
    // Lỗi kết nối: dừng reconnect tự động để tránh phát lại run đã kết thúc.
    close();
    h.onConnectionError?.();
  });
  return { close };
}
