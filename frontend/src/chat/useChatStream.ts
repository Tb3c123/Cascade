import { useCallback, useEffect, useRef, useState } from "react";
import { ApiError, listMessages, openThreadStream, sendMessage, stopRun } from "../api";
import type { StreamHandle } from "../api/stream";
// biome-ignore format: Keep the type imports within the file line cap.
import type { MessageRow, QuestionPrompt, SendMessageReq, SwitchBannerInfo, ToolLogEntry, WorkerRunEntry } from "../api/types";
import { vi } from "../shared/vi";
import { updateWorkers } from "./workerRuns";

// biome-ignore format: Keep the typed state shape readable within the file line cap.
const initial = {
  loading: false, messages: [] as MessageRow[], activeRunId: null as string | null, streamingMsgId: null as string | null,
  toolsByMsg: {} as Record<string, ToolLogEntry[]>, thinkingByMsg: {} as Record<string, string>, questionsByMsg: {} as Record<string, QuestionPrompt>, banners: [] as SwitchBannerInfo[], workersByMsg: {} as Record<string, WorkerRunEntry[]>,
  modelByMsg: {} as Record<string, string>, contextGuard: "none" as "none" | "warn" | "rollover_due", streamError: "",
  turnCount: null as number | null, rolloverTurns: null as number | null,
};
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function useChatStream() {
  const [state, set] = useState(initial);
  const [activeRunThreadId, setRunThread] = useState<string | null>(null);
  const stream = useRef<StreamHandle | null>(null);
  const view = useRef<string | null>(null);
  const generation = useRef(0);
  const pending = useRef(false);
  const run = useRef<{ thread: string; id: string; msg: string } | null>(null);
  const finish = useCallback(() => {
    stream.current?.close(); stream.current = null; run.current = null; pending.current = false;
    setRunThread(null); set((s) => ({ ...s, activeRunId: null, streamingMsgId: null }));
  }, []);
  const connect = useCallback((thread: string, id: string, msg: string, epoch: number) => {
    run.current = { thread, id, msg };
    setRunThread(thread);
    const current = () => generation.current === epoch;
    let replay = "";
    let failure: { from: SwitchBannerInfo["from"]; reason: string } | null = null;
    stream.current = openThreadStream(thread, id, {
      onToken: (e) => {
        if (!current()) return;
        replay += e.text;
        set((s) => ({ ...s, messages: s.messages.map((m) => m.id === e.message_id ? { ...m, content: replay } : m) }));
      },
      onThinking: (e) => {
        if (current()) set((s) => ({ ...s, thinkingByMsg: { ...s.thinkingByMsg, [e.message_id]: (s.thinkingByMsg[e.message_id] ?? "") + e.text } }));
      },
      onTool: (e) => {
        if (current()) set((s) => ({ ...s, toolsByMsg: { ...s.toolsByMsg,
          [msg]: [...(s.toolsByMsg[msg] ?? []).filter((t) => t.tool_id !== e.tool_id), e] } }));
      },
      onWorker: (e) => {
        if (current()) set((s) => ({ ...s, workersByMsg: updateWorkers(s.workersByMsg, e) }));
      },
      onQuestion: (e) => {
        if (current()) set((s) => ({ ...s, questionsByMsg: { ...s.questionsByMsg, [e.message_id]: e.question } }));
      },
      onHandoff: (e) => {
        if (!current()) return;
        const from = failure?.from ?? e.from_cli;
        const reason = failure?.reason ?? e.reason ?? e.kind;
        failure = null;
        set((s) => ({ ...s, banners: from && from !== e.to_cli ? [...s.banners, { from, to: e.to_cli, reason }] : s.banners,
          messages: s.messages.map((m) => m.id === msg ? { ...m, cli: e.to_cli } : m) }));
      },
      onFailover: (e) => {
        failure = { from: e.from_cli, reason: e.reason };
        if (current()) set((s) => ({ ...s, toolsByMsg: { ...s.toolsByMsg,
          [msg]: [...(s.toolsByMsg[msg] ?? []), { tool_id: `failover-${Date.now()}`, name: e.from_cli,
            phase: "failover", summary: `${e.from_model}: ${e.reason}` }] } }));
      },
      onDone: (e) => {
        if (!current()) return;
        let hasRunning = false;
        set((s) => {
          hasRunning = (s.workersByMsg[msg] ?? []).some((w) => w.status === "running");
          return { ...s, messages: s.messages.map((m) => m.id === e.message_id ? { ...m, cli: e.cli, status: e.status } : m),
            modelByMsg: { ...s.modelByMsg, [msg]: e.model }, turnCount: e.turn_count ?? s.turnCount, rolloverTurns: e.rollover_turns ?? s.rolloverTurns,
            contextGuard: e.context_guard === "warn" || e.context_guard === "rollover_due" ? e.context_guard : "none" };
        });
        const switched = failure;
        if (switched && switched.from !== e.cli) set((s) => ({ ...s, banners: [...s.banners, { ...switched, to: e.cli }] }));
        finish();
        if (hasRunning) setTimeout(() => {
          if (current() && view.current === thread) void listMessages(thread).then((p) => {
            if (current() && view.current === thread) set((s) => {
              const w = { ...s.workersByMsg }; delete w[msg];
              return { ...s, workersByMsg: w, messages: [...p.items].sort((a, b) => a.seq - b.seq) };
            });
          }).catch(() => {});
        }, 2500);
      },
      onError: (e) => {
        if (!current()) return;
        set((s) => ({ ...s, streamError: e.message || vi.chat.sendFailed,
          messages: s.messages.map((m) => m.id === msg ? { ...m, status: "error" } : m) }));
        finish();
      },
      onConnectionError: () => { if (current()) set((s) => ({ ...s, streamError: vi.chat.streamLost })); },
    });
  }, [finish]);
  const loadMessages = useCallback(async (thread: string | null, resumeRunId?: string | null) => {
    if (view.current === thread && pending.current) return;
    const epoch = ++generation.current;
    stream.current?.close();
    view.current = thread;
    pending.current = false;
    run.current = null;
    set({ ...initial, loading: !!thread });
    if (!thread) { setRunThread(null); return; }
    try {
      const page = await listMessages(thread);
      if (generation.current !== epoch) return;
      const messages = [...page.items].sort((a, b) => a.seq - b.seq);
      const msg = messages.find((m) => m.run_id === resumeRunId && m.role === "assistant");
      set({ ...initial, messages, activeRunId: resumeRunId ?? null, streamingMsgId: msg?.id ?? null });
      if (resumeRunId && msg) connect(thread, resumeRunId, msg.id, epoch);
    } catch (err) { if (generation.current === epoch) set((s) => ({ ...s, loading: false, streamError: err instanceof ApiError && err.status === 404 ? "" : vi.errors.network })); }
  }, [connect]);
  const sendTurn = useCallback(async (thread: string, req: SendMessageReq) => {
    if (pending.current || run.current) return false;
    pending.current = true;
    view.current = thread;
    const epoch = ++generation.current;
    stream.current?.close();
    const temp = typeof crypto.randomUUID === "function" ? crypto.randomUUID() : `tmp-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
    const base = { thread_id: thread, run_id: "", cli: req.cli && req.cli !== "auto" ? req.cli : null, status: "pending", created_at: Date.now() / 1000 };
    set((s) => ({ ...s, loading: false, streamError: "", streamingMsgId: temp,
      messages: [...s.messages, { ...base, id: `${temp}-user`, seq: s.messages.length + 1, role: "user", content: req.content },
        { ...base, id: temp, seq: s.messages.length + 2, role: "assistant", content: "" }] }));
    try {
      const result = await sendMessage(thread, req);
      if (generation.current !== epoch) return true;
      set((s) => ({ ...s, activeRunId: result.run_id, streamingMsgId: result.message_id,
        modelByMsg: { ...s.modelByMsg, [result.message_id]: `${result.model} · ${result.effort}` },
        messages: s.messages.map((m) => m.id === temp ? { ...m, id: result.message_id, run_id: result.run_id,
          cli: result.cli, status: "running" } : m.id === `${temp}-user` ? { ...m, run_id: result.run_id, status: "done" } : m) }));
      connect(thread, result.run_id, result.message_id, epoch);
      return true;
    } catch (err) {
      if (generation.current === epoch) { set((s) => ({ ...s, messages: s.messages.filter((m) => m.id !== temp && m.id !== `${temp}-user`), streamError: err instanceof Error && err.message ? err.message : vi.chat.sendFailed })); finish(); }
      return false;
    } finally { if (generation.current === epoch) pending.current = false; }
  }, [connect, finish]);
  const stop = async () => {
    const target = run.current;
    if (!target) return;
    try { await stopRun(target.thread, target.id); if (run.current !== target) return; set((s) => ({ ...s, messages: s.messages.map((m) => m.id === target.msg ? { ...m, status: "cancelled" } : m) })); finish(); }
    catch { if (run.current === target) set((s) => ({ ...s, streamError: vi.errors.network })); }
  };
  useEffect(() => () => { ++generation.current; stream.current?.close(); }, []);
  return { ...state, activeRunThreadId, loadMessages, sendTurn, stop,
    clearGuard: () => set((s) => ({ ...s, contextGuard: "none", turnCount: null })), clearStreamError: () => set((s) => ({ ...s, streamError: "" })) };
}
