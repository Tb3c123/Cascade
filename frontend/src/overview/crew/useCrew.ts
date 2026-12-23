import { useCallback, useEffect, useRef, useState } from "react";
import { type CrewAction, type CrewSnapshot, approveCrew, getCrew } from "./crewApi";

const POLL_MS = 3000;

/** `crew`: undefined là đang tải, null là Thread chưa có phiên Bàn tròn. */
export function useCrew(threadId: string | null | undefined, running: boolean) {
  const [crew, setCrew] = useState<CrewSnapshot | null | undefined>(threadId ? undefined : null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  // Phản hồi cũ về muộn không được ghi đè dữ liệu mới hơn.
  const sent = useRef(0);
  const applied = useRef(0);

  const load = useCallback(async () => {
    if (!threadId) return;
    const seq = ++sent.current;
    try {
      const next = await getCrew(threadId);
      if (seq < applied.current) return;
      applied.current = seq;
      setCrew(next);
      setError("");
    } catch {
      if (seq >= applied.current) setError("Không đọc được Bàn tròn.");
    }
  }, [threadId]);

  const poll = running || crew?.session.status === "active";
  // biome-ignore lint/correctness/useExhaustiveDependencies: `running` đổi thì đọc lại ngay.
  useEffect(() => {
    void load();
  }, [load, running]);
  useEffect(() => {
    if (!poll) return;
    const timer = window.setInterval(() => void load(), POLL_MS);
    return () => window.clearInterval(timer);
  }, [poll, load]);

  const act = async (action: CrewAction) => {
    if (!threadId || !crew) return;
    setBusy(true);
    try {
      const next = await approveCrew(threadId, crew.session.id, action);
      applied.current = ++sent.current;
      setCrew(next);
      setError("");
    } catch (e) {
      await load();
      setError(e instanceof Error && e.message ? e.message : "Không thực hiện được thao tác.");
    } finally {
      setBusy(false);
    }
  };

  return { crew, error, busy, act, reload: load };
}
