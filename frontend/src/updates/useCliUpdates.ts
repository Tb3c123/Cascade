import { useCallback, useEffect, useState } from "react";
import { type CliUpdateInfo, getUpdates } from "../api/updates";
import { getStored } from "../shared/hooks/alertStorage";
import { useCliJobs } from "./useCliJobs";

const SEEN_KEY = "cascade_updates_seen";
const EVERY_MS = 6 * 3600 * 1000;

export function useCliUpdates() {
  const [items, setItems] = useState<CliUpdateInfo[]>([]);
  const [seen, setSeen] = useState(() => getStored(SEEN_KEY) ?? "");

  const refresh = useCallback(async (force = false) => {
    try {
      setItems((await getUpdates(force)).items);
      return true;
    } catch {
      return false; // Giữ dữ liệu cũ.
    }
  }, []);

  useEffect(() => {
    void refresh();
    const timer = setInterval(() => void refresh(), EVERY_MS);
    return () => clearInterval(timer);
  }, [refresh]);

  // Chỉ báo một lần cho mỗi tổ hợp phiên bản mới.
  const fresh = items.filter((i) => i.update_available).map((i) => `${i.cli} ${i.latest}`).join(", ");
  const dismiss = () => {
    setSeen(fresh);
    try { localStorage.setItem(SEEN_KEY, fresh); } catch { /* chế độ riêng tư */ }
  };

  const { jobs, act } = useCliJobs(refresh);

  return { items, jobs, act, toast: fresh && fresh !== seen ? fresh : "", dismiss };
}
