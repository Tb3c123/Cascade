import { useCallback, useEffect, useState } from "react";
import { type CliUpdateInfo, getUpdates } from "../api/updates";
import { getStored } from "../shared/alertStorage";

const SEEN_KEY = "cascade_updates_seen";
const EVERY_MS = 6 * 3600 * 1000;

export function useCliUpdates() {
  const [items, setItems] = useState<CliUpdateInfo[]>([]);
  const [seen, setSeen] = useState(() => getStored(SEEN_KEY) ?? "");

  const refresh = useCallback(async (force = false) => {
    try {
      setItems((await getUpdates(force)).items);
    } catch {
      // Giữ dữ liệu cũ; popover báo "không kiểm tra được" khi chưa có gì.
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

  return { items, refresh, toast: fresh && fresh !== seen ? fresh : "", dismiss };
}
