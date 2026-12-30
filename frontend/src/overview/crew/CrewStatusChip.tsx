import { useEffect, useState } from "react";
import { type CrewSnapshot, getCrew } from "./crewApi";

interface Props {
  threadId: string | null;
  running: boolean;
  onOpen: () => void;
}

/** Chip thông báo Bàn tròn (chờ duyệt / đang hoạt động) trên Topbar; bấm 1 lần mở side tab Crew. */
export function CrewStatusChip({ threadId, running, onOpen }: Props) {
  const [snap, setSnap] = useState<CrewSnapshot | null>(null);

  useEffect(() => {
    if (!threadId) {
      setSnap(null);
      return;
    }
    let alive = true;
    const load = () =>
      getCrew(threadId)
        .then((next) => { if (alive) setSnap(next); })
        .catch(() => { /* Bỏ qua lỗi nền */ });
    void load();
    const timer = window.setInterval(() => { if (!document.hidden) void load(); }, running ? 3000 : 12000);
    return () => { alive = false; window.clearInterval(timer); };
  }, [threadId, running]);

  const status = snap?.session.status;
  // Phiên dây chuyền đã có Dock trong khung chat, không hiện chip trùng.
  if (!snap || snap.session.mode === "factory" || (status !== "proposed" && status !== "active")) return null;
  const working = snap.members.filter((m) => m.state === "working").length;
  const label = status === "proposed"
    ? "Bàn tròn chờ duyệt"
    : working > 0
      ? `Bàn tròn đang chạy · ${working}/${snap.members.length} ghế`
      : "Bàn tròn đang mở";

  return (
    <button type="button" className="btn ghost crew-chip" title="Mở side tab Bàn tròn" onClick={onOpen}>
      <span className="crew-chip-dot" aria-hidden="true" />
      <span>{label}</span>
    </button>
  );
}
