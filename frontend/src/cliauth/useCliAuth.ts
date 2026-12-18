import { useCallback, useEffect, useState } from "react";
import { type AuthState, getCliAuth } from "./api";

const POLL_MS = 60_000;

/** Trạng thái đăng nhập 3 CLI; đọc lại mỗi phút và khi quay lại tab. */
export function useCliAuth() {
  const [items, setItems] = useState<AuthState[]>([]);
  const [error, setError] = useState(false);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async (force = false) => {
    if (force) setBusy(true);
    try {
      setItems((await getCliAuth(force)).items);
      setError(false);
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  }, []);

  useEffect(() => {
    void load();
    const timer = window.setInterval(() => void load(), POLL_MS);
    const onFocus = () => document.visibilityState === "visible" && void load();
    document.addEventListener("visibilitychange", onFocus);
    return () => { window.clearInterval(timer); document.removeEventListener("visibilitychange", onFocus); };
  }, [load]);

  const refresh = useCallback(() => load(true), [load]);
  return { items, error, busy, refresh };
}
