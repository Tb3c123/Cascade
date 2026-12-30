import { type MutableRefObject, useState } from "react";
import { ApiError } from "../api/client";
import { stopWorker } from "../api/threads";
import { sendFactoryAction } from "./api";
import { publishFactory } from "./store";
import { fx } from "./text";
import type { FactoryAction, FactorySnapshot } from "./types";

export interface ChatBridge { busy: boolean; onContinue: (text: string) => Promise<boolean>; onStopRun: () => unknown }

/** Thao tác cổng duyệt; duyệt hoặc thêm vòng xong mà chat đang rảnh thì gửi tin cho Lead chạy tiếp. */
export function useFactoryAction(factory: FactorySnapshot, chat: MutableRefObject<ChatBridge>, reload: () => unknown) {
  const [pending, setPending] = useState<FactoryAction | "resume" | null>(null);
  const [failed, setFailed] = useState<{ sid: string; message: string } | null>(null);
  const [resumeSid, setResume] = useState<string | null>(null);
  const sid = factory.session_id;
  const resume = async () => {
    if (chat.current.busy) return;
    setPending("resume");
    const sent = await chat.current.onContinue(fx.continueText).catch(() => false);
    setResume(sent ? null : sid);
    setPending(null);
  };
  const act = async (action: FactoryAction) => {
    setPending(action);
    setFailed(null);
    try {
      publishFactory(await sendFactoryAction(factory.thread_id, sid, action));
      if (action === "approve" || action === "extend") await resume();
      if (action === "abort") setResume(null);
    } catch (e) {
      setFailed({ sid, message: e instanceof ApiError && e.status !== 0 && e.message ? e.message : fx.actionFailed });
      void reload();
    } finally { setPending(null); }
  };
  /** Máy chủ chỉ ghi trạng thái hủy: Dock phải tự dừng worker và lượt của Lead. */
  const stop = async () => {
    const running = factory.steps.flatMap((s) => (s.status === "running" && s.worker_id ? [s.worker_id] : []));
    await act("abort");
    await Promise.allSettled(running.map((id) => stopWorker(factory.thread_id, id)));
    if (chat.current.busy) await chat.current.onStopRun();
  };
  return { act, stop, resume, pending, error: failed?.sid === sid ? failed.message : "", needsResume: resumeSid === sid };
}
