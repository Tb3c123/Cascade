import { useEffect, useState } from "react";
import type { MessageRow, SendMessageReq, ThreadRow } from "../api/types";
import type { OnDispatched } from "./dispatchTypes";
import { fx } from "./text";

interface Deps {
  activeId: string | null;
  ready: boolean;
  messages: MessageRow[];
  sendTurn: (thread: string, req: SendMessageReq) => Promise<boolean>;
  upsert: (row: ThreadRow) => void;
  open: (id: string) => void;
  inject: (text: string) => void;
}

/** Mở Thread Factory vừa điều lệnh rồi gửi tin cho Lead. Gọi sau effect loadMessages của App. */
export function useFactoryLaunch(d: Deps): OnDispatched {
  const [waiting, setWaiting] = useState<ThreadRow | null>(null);
  // Chờ tin giao việc của Thread mới hiện ra: gửi sớm hơn sẽ làm rơi lịch sử đang tải.
  const loaded = !!waiting && waiting.id === d.activeId && d.ready && d.messages.some((m) => m.thread_id === waiting.id);
  // biome-ignore lint/correctness/useExhaustiveDependencies: chỉ chạy một lần khi Thread đã nạp.
  useEffect(() => {
    if (!waiting || !loaded) return;
    setWaiting(null);
    void d.sendTurn(waiting.id, { content: fx.continueText, cli: waiting.preferred_cli, tier: waiting.preferred_tier, auto_failover: true })
      .then((sent) => { if (!sent) d.inject(fx.continueText); });
  }, [loaded]);
  return (thread, created) => {
    d.upsert(thread);
    if (created) setWaiting(thread);
    d.open(thread.id);
  };
}
