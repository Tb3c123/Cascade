import { useCallback, useRef, useState } from "react";

/** Việc nào đang chạy (để đúng nút đó xoay), kèm khóa chống bấm dồn. */
export function useBusy() {
  const [busy, setBusy] = useState<string | null>(null);
  const lock = useRef(false);
  const run = useCallback(async (key: string, job: () => unknown) => {
    if (lock.current) return;
    lock.current = true;
    setBusy(key);
    try {
      await job();
    } finally {
      lock.current = false;
      setBusy(null);
    }
  }, []);
  return [busy, run] as const;
}
