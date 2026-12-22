import { useCallback, useEffect, useRef, useState } from "react";
import { compactThread, rolloverThread } from "./api";
import type { CliName, SendMessageReq, ThreadRow, TierName } from "./api/types";
import type { useChatStream } from "./chat/useChatStream";
import { HANDOFF_REQUEST } from "./shared/hooks/handoffPrompt";
import { vi } from "./shared/vi";

type Chat = Omit<ReturnType<typeof useChatStream>, "workersByMsg">;
// biome-ignore format: Keep this component or hook within the agreed file line cap.
interface Deps {
  chat: Chat; activeId: string | null; cli: CliName; tier: TierName; autoWrap: boolean;
  upsert: (row: ThreadRow) => void; select: (id: string) => Promise<void>;
  isActive: (id: string) => boolean; inject: (text: string) => void; onError: (message: string) => void;
  refreshSessions?: () => void;
}

/** Wrap-up: CLI viết prompt bàn giao ngay trong chat cũ, xong mới tạo chat mới và điền vào ô nhập. */
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function useWrapUp(d: Deps) {
  const [busy, setBusy] = useState(false);
  const [compactBusy, setCompactBusy] = useState(false);
  const [waiting, setWaiting] = useState<string | null>(null);
  const lock = useRef(false); // chặn bấm dồn trước khi vẽ lại
  const autoFired = useRef<string | null>(null);
  const seen = useRef<Chat["lastDone"]>(null);
  const deps = useRef(d);
  deps.current = d;

  const release = useCallback(() => { lock.current = false; setBusy(false); setWaiting(null); }, []);
  const open = useCallback(async (res: Awaited<ReturnType<typeof rolloverThread>>, from: string) => {
    const { upsert, isActive, select, inject } = deps.current;
    if (!res.new_thread) return;
    upsert(res.new_thread);
    if (!isActive(from)) return;
    await select(res.new_thread.id);
    if (res.handoff_prompt && isActive(res.new_thread.id)) inject(res.handoff_prompt);
  }, []);
  const finish = useCallback(async (from: string, zeroCost = false) => {
    try { await open(await rolloverThread(from, false, zeroCost), from); }
    catch { deps.current.onError(vi.errors.generic); }
    finally { release(); }
  }, [open, release]);
  /** Chat mới (0 token): ghép tóm tắt từ SQLite + git status, không gọi lại LLM. */
  const quick = useCallback(() => {
    const { activeId: id, chat, onError } = deps.current;
    if (!id || lock.current || chat.streamingMsgId) return;
    lock.current = true; setBusy(true);
    onError("");
    void finish(id, true);
  }, [finish]);
  const compact = useCallback(async (targetCli: CliName) => {
    const { activeId: id, chat, onError, refreshSessions } = deps.current;
    if (!id || lock.current || chat.streamingMsgId) return;
    lock.current = true; setCompactBusy(true); onError("");
    try { await compactThread(id, targetCli); refreshSessions?.(); }
    catch (e) { onError(e instanceof Error ? e.message : vi.errors.generic); }
    finally { lock.current = false; setCompactBusy(false); }
  }, []);
  const start = useCallback(async () => {
    const { activeId: id, chat, cli, tier } = deps.current;
    if (!id || lock.current || chat.streamingMsgId) return;
    lock.current = true; setBusy(true);
    autoFired.current = id; // bấm Dừng thì không tự chạy lại
    deps.current.onError("");
    try {
      const res = await rolloverThread(id, true);
      if (!res.needs_handoff) { await open(res, id); release(); return; }
      const req: SendMessageReq = { content: HANDOFF_REQUEST, cli, tier, auto_failover: true };
      // Gửi không được (hết quota…) thì ghép bản dự phòng ngay.
      if (await chat.sendTurn(id, req)) setWaiting(id);
      else await finish(id);
    } catch { deps.current.onError(vi.errors.generic); release(); }
  }, [open, finish, release]);

  const { chat, activeId, autoWrap } = d;
  useEffect(() => {
    if (!waiting) return;
    if (activeId !== waiting) { release(); return; }
    if (chat.streamingMsgId) return;
    const reply = [...chat.messages].reverse().find((m) => m.role === "assistant");
    setWaiting(null);
    if (reply?.status === "cancelled") release();
    else void finish(waiting);
  }, [waiting, activeId, chat.streamingMsgId, chat.messages, finish, release]);
  useEffect(() => {
    const done = chat.lastDone;
    if (!done?.due) { autoFired.current = null; return; }
    if (chat.streamingMsgId || seen.current === done) return;
    // Mỗi lượt chỉ xét một lần, ngay khi vừa xong: bật công tắc hay hạ giới hạn sau đó không làm chat tự nhảy.
    seen.current = done;
    if (!autoWrap || !activeId || busy || autoFired.current === activeId) return;
    void start();
  }, [chat.lastDone, chat.streamingMsgId, autoWrap, activeId, busy, start]);
  return { busy, compactBusy, compact, quick, start: () => void start() };
}
