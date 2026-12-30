import { useCallback, useEffect, useRef, useState } from "react";
import { ApiError, listMessages, sendMessage, stopRun } from "../api";
import type { StreamHandle } from "../api/stream";
import type { MessageRow, SendMessageReq } from "../api/types";
import { vi } from "../shared/vi";
import { initialChat as initial } from "./chatState";
import { keepQueued, optimisticTurn, startTurn } from "./optimisticTurn";
import { openRunStream } from "./runStream";
import { useOlderMessages } from "./useOlderMessages";
import { cancelWorkers } from "./workerRuns";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function useChatStream() {
  const [state, set] = useState(initial);
  const [activeRunThreadId, setRunThread] = useState<string | null>(null);
  const stream = useRef<StreamHandle | null>(null);
  const view = useRef<string | null>(null);
  const generation = useRef(0);
  const pending = useRef(false);
  const run = useRef<{ thread: string; id: string; msg: string } | null>(null);
  const older = useOlderMessages(state, set, view);
  const finish = useCallback(() => {
    stream.current?.close(); stream.current = null; run.current = null; pending.current = false;
    setRunThread(null); set((s) => ({ ...s, activeRunId: null, streamingMsgId: null, runInfo: null }));
  }, []);
  const connect = useCallback((thread: string, id: string, msg: string, epoch: number) => {
    run.current = { thread, id, msg };
    setRunThread(thread);
    stream.current = openRunStream({ thread, id, msg, set, finish, current: () => generation.current === epoch, viewing: () => view.current === thread });
  }, [finish]);
  const loadMessages = useCallback(async (thread: string | null, resumeRunId?: string | null) => {
    if (view.current === thread && pending.current) return;
    const epoch = ++generation.current;
    stream.current?.close();
    view.current = thread;
    pending.current = false;
    run.current = null;
    older.reset();
    set({ ...initial, loading: !!thread });
    if (!thread) { setRunThread(null); return; }
    try {
      const page = await listMessages(thread);
      if (generation.current !== epoch) return;
      const messages = page.items;
      const msg = messages.find((m) => m.run_id === resumeRunId && m.role === "assistant");
      set({ ...initial, messages, segments: page.segments ?? [], skillsByMsg: page.skills ?? {}, hasOlder: page.has_older, totalCount: page.total_count, activeRunId: resumeRunId ?? null, streamingMsgId: msg?.id ?? null });
      if (resumeRunId && msg) connect(thread, resumeRunId, msg.id, epoch);
    } catch (err) { if (generation.current === epoch) set((s) => ({ ...s, loading: false, streamError: err instanceof ApiError && err.status === 404 ? "" : vi.errors.network })); }
  }, [connect, older.reset]);
  const sendTurn = useCallback(async (thread: string, req: SendMessageReq, attachments?: MessageRow["attachments"]) => {
    if (pending.current || run.current) return false;
    pending.current = true;
    view.current = thread;
    const epoch = ++generation.current;
    stream.current?.close();
    const temp = typeof crypto.randomUUID === "function" ? crypto.randomUUID() : `tmp-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
    const base = { thread_id: thread, run_id: "", cli: req.cli && req.cli !== "auto" ? req.cli : null, status: "pending", created_at: Date.now() / 1000 };
    set((s) => ({ ...s, loading: false, streamError: "", streamingMsgId: temp, totalCount: s.totalCount + 2,
      messages: [...s.messages, ...optimisticTurn(base, temp, s.messages.at(-1)?.seq ?? 0, req.content, attachments)] }));
    try {
      const result = await sendMessage(thread, req);
      if (generation.current !== epoch) return true;
      if ("queued" in result) { set((s) => ({ ...s, totalCount: s.totalCount - 1, messages: keepQueued(s.messages, temp) })); finish(); return true; }
      set((s) => ({ ...s, activeRunId: result.run_id, streamingMsgId: result.message_id,
        modelByMsg: { ...s.modelByMsg, [result.message_id]: `${result.model} · ${result.effort}` },
        messages: startTurn(s.messages, temp, result) }));
      connect(thread, result.run_id, result.message_id, epoch);
      return true;
    } catch (err) {
      if (generation.current === epoch) { set((s) => ({ ...s, totalCount: s.totalCount - 2, messages: s.messages.filter((m) => m.id !== temp && m.id !== `${temp}-user`), streamError: err instanceof Error && err.message ? err.message : vi.chat.sendFailed })); finish(); }
      return false;
    } finally { if (generation.current === epoch) pending.current = false; }
  }, [connect, finish]);
  const stop = async () => {
    const target = run.current;
    if (!target) return;
    try { await stopRun(target.thread, target.id); set((s) => ({ ...s, workersByMsg: cancelWorkers(s.workersByMsg, target.msg) })); if (run.current !== target) return; set((s) => ({ ...s, messages: s.messages.map((m) => m.id === target.msg ? { ...m, status: "cancelled" } : m) })); finish(); }
    catch { if (run.current === target) set((s) => ({ ...s, streamError: vi.errors.network })); }
  };
  useEffect(() => () => { ++generation.current; stream.current?.close(); }, []);
  return { ...state, activeRunThreadId, loadOlder: older.loadOlder, loadMessages, sendTurn, stop, clearStreamError: () => set((s) => ({ ...s, streamError: "" })) };
}
