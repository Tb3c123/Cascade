import { useCallback, useRef, useState } from "react";
import { compactThread } from "../api";
import type { CliName } from "../api/types";
import { vi } from "../shared/vi";

interface Deps {
  activeId: string | null;
  streaming: boolean;
  onError: (message: string) => void;
  refreshSessions?: () => void;
}

/** Nén ngữ cảnh tại chỗ (/compact) của CLI đang chọn. */
export function useCompact(d: Deps) {
  const [busy, setBusy] = useState(false);
  const lock = useRef(false); // chặn bấm dồn trước khi vẽ lại
  const deps = useRef(d);
  deps.current = d;
  const compact = useCallback(async (cli: CliName) => {
    const { activeId, streaming, onError, refreshSessions } = deps.current;
    if (!activeId || lock.current || streaming) return;
    lock.current = true;
    setBusy(true);
    onError("");
    try {
      await compactThread(activeId, cli);
      refreshSessions?.();
    } catch (e) {
      onError(e instanceof Error ? e.message : vi.errors.generic);
    } finally {
      lock.current = false;
      setBusy(false);
    }
  }, []);
  return { busy, compact };
}
