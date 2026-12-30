import { type MutableRefObject, useState } from "react";
import { ApiError } from "../api/client";
import { dispatchFactory } from "./api";
import { badgeOf } from "./badge";
import { dropFactory, publishFactory } from "./store";
import { fx } from "./text";
import type { FactorySnapshot } from "./types";
import type { ChatBridge } from "./useFactoryAction";

/** Nút "Duyệt & chuyển sang Factory" ở phòng Trao đổi; trạng thái gắn theo phiên. */
export function useDispatch(factory: FactorySnapshot, chat: MutableRefObject<ChatBridge>) {
  const sid = factory.session_id;
  const [pending, setPending] = useState<string | null>(null);
  const [picked, setPicked] = useState<{ sid: string; on: boolean } | null>(null);
  const [failed, setFailed] = useState<{ sid: string; message: string; busy: boolean } | null>(null);
  const worktree = picked?.sid === sid && picked.on;
  const run = async () => {
    const source = factory.thread_id;
    const done = chat.current.onDispatched;
    setPending(sid);
    setFailed(null);
    try {
      const res = await dispatchFactory(source, { session_id: sid, worktree });
      dropFactory(source);
      publishFactory(res.factory);
      done?.({ ...res.thread, factory_badge: badgeOf(res.factory) }, res.created);
    } catch (e) {
      const busy = e instanceof ApiError && e.code === "factory_tree_busy";
      if (busy) setPicked({ sid, on: true });
      const message = busy ? fx.treeBusy : e instanceof ApiError && e.status !== 0 && e.message ? e.message : fx.actionFailed;
      setFailed({ sid, message, busy });
    } finally { setPending(null); }
  };
  const error = failed?.sid === sid ? failed : null;
  return { run, worktree, setWorktree: (on: boolean) => setPicked({ sid, on }), pending: pending === sid,
    error: error?.message ?? "", treeBusy: !!error?.busy };
}
