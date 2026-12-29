import { useEffect, useRef, useState } from "react";
import { ApiError, getWorktreeStatus, retryWorktree } from "../api";
import { vi } from "../shared/vi";
import { type WorktreeState, worktreeStateOf, type WorktreeStatus } from "./worktreeModel";

const POLL_MS = 600;

/** Theo dõi worktree của một chat: poll khi đang chuẩn bị, báo `onReady` một lần khi xong. Dùng với `key={threadId}`. */
export function useWorktreeState(threadId: string, initial: WorktreeState | null | undefined, onReady?: (hadPending: boolean) => void) {
  const [status, setStatus] = useState<WorktreeStatus | null>(null);
  const [round, setRound] = useState(0);
  const [retrying, setRetrying] = useState(false);
  const [retryError, setRetryError] = useState("");
  const ready = useRef(onReady);
  ready.current = onReady;
  const seen = useRef({ preparing: worktreeStateOf(initial) === "preparing", pending: false });

  useEffect(() => {
    if (round === 0 && worktreeStateOf(initial) === "ready") return;
    let alive = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const tick = async () => {
      try {
        const next = await getWorktreeStatus(threadId);
        if (!alive) return;
        setStatus(next);
        seen.current.pending ||= next.has_pending;
        if (next.state === "preparing") {
          seen.current.preparing = true;
          timer = setTimeout(tick, POLL_MS);
        } else if (next.state === "ready" && seen.current.preparing) {
          seen.current.preparing = false;
          ready.current?.(seen.current.pending);
        }
      } catch (e) {
        if (alive && !(e instanceof ApiError && e.status === 404)) timer = setTimeout(tick, POLL_MS);
      }
    };
    void tick();
    return () => { alive = false; clearTimeout(timer); };
  }, [threadId, initial, round]);

  const retry = async () => {
    setRetrying(true);
    setRetryError("");
    try {
      const next = await retryWorktree(threadId);
      seen.current.preparing = true;
      setStatus(next);
      setRound((r) => r + 1);
    } catch (e) {
      setRetryError(e instanceof ApiError && e.status > 0 && e.message ? e.message : vi.errors.network);
    } finally {
      setRetrying(false);
    }
  };
  return { state: status?.state ?? worktreeStateOf(initial), status, retry, retrying, retryError };
}
