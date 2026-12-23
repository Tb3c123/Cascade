import { useCallback, useEffect, useRef, useState } from "react";
import { getKanboardTasks } from "../api/integrations/kanboard";
import type { KanboardBoardResp } from "../api/types";
import { useBusy } from "../shared/busy/useBusy";
import { errorText } from "./text";

/** Dữ liệu một bảng; component dùng hook này phải có `key={projectId}`. */
export function useBoard(projectId: number) {
  const [board, setBoard] = useState<KanboardBoardResp>();
  const [error, setError] = useState("");
  const [busy, task] = useBusy();
  const alive = useRef(true);
  const latest = useRef(0);
  const refresh = useCallback(async () => {
    const version = ++latest.current;
    const result = await getKanboardTasks(projectId);
    if (alive.current && version === latest.current) setBoard(result);
  }, [projectId]);
  const run = (key: string, action: () => Promise<unknown>) => task(key, () => {
    setError("");
    return action().catch((failure) => setError(errorText(failure)));
  });
  useEffect(() => {
    alive.current = true;
    refresh().catch((failure) => { if (alive.current) setError(errorText(failure)); });
    return () => { alive.current = false; };
  }, [refresh]);
  // Chỉ hỏi lại máy chủ khi còn thẻ có hội thoại đang chạy.
  const running = Object.values(board?.linked_threads ?? {}).some((list) => list.some((t) => t.has_active_run));
  useEffect(() => {
    if (!running) return;
    const timer = setInterval(() => { void refresh().catch(() => {}); }, 5000);
    return () => clearInterval(timer);
  }, [running, refresh]);
  return { board, error: error || board?.error || "", busy, run, refresh };
}
