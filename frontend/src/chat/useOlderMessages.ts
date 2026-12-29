import { type Dispatch, type MutableRefObject, type SetStateAction, useCallback, useRef } from "react";
import { listMessages } from "../api";
import { vi } from "../shared/vi";
import type { ChatState } from "./chatState";
import { prependOlder } from "./messagePaging";

/** Tải trang tin cũ hơn của chat đang xem. `reset` bỏ kết quả đang chờ khi chat được nạp lại. */
export function useOlderMessages(state: ChatState, set: Dispatch<SetStateAction<ChatState>>, view: MutableRefObject<string | null>) {
  const latest = useRef(state);
  latest.current = state;
  const epoch = useRef(0);
  const busy = useRef(false);
  const reset = useCallback(() => {
    epoch.current++;
    busy.current = false;
  }, []);
  const loadOlder = useCallback(async () => {
    const thread = view.current;
    const before = latest.current.messages[0]?.seq;
    if (!thread || before === undefined || !latest.current.hasOlder || busy.current) return;
    const at = epoch.current;
    busy.current = true;
    set((s) => ({ ...s, loadingOlder: true, olderFailed: false }));
    try {
      const page = await listMessages(thread, before);
      if (epoch.current === at) set((s) => ({ ...s, ...prependOlder(s, page), loadingOlder: false }));
    } catch {
      if (epoch.current === at) set((s) => ({ ...s, loadingOlder: false, olderFailed: true, streamError: vi.errors.network }));
    } finally {
      if (epoch.current === at) busy.current = false;
    }
  }, [set, view]);
  return { loadOlder, reset };
}
