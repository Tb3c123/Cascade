import { useEffect, useState } from "react";
import { errorText } from "../../api/rooms";
import type { RoomEntry } from "../TeamsView";
import { listIssueThreads } from "../cloneApi";
import { type IssueThread, threadState, trustLabel } from "../cloneModel";

interface Props { room: RoomEntry; issueId: string; signal: string; onOpenThread: (id: string) => void }

/** Các chat của Issue nằm trên máy này (Host lẫn Member), đọc lại được sau khi tải trang. */
export function IssueThreads({ room, issueId, signal, onOpenThread }: Props) {
  const [items, setItems] = useState<IssueThread[] | null>(null);
  const [error, setError] = useState("");
  const [tick, setTick] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `signal` và `tick` yêu cầu đọc lại.
  useEffect(() => {
    let alive = true;
    listIssueThreads(room.hostUrl, room.roomId, issueId)
      .then((res) => { if (alive) { setItems(res.items); setError(""); } })
      .catch((e) => { if (alive) setError(errorText(e)); });
    return () => { alive = false; };
  }, [room.hostUrl, room.roomId, issueId, signal, tick]);
  // Chỉ hỏi lại định kỳ khi còn phiên đang bận.
  const busy = !!items?.some((t) => t.busy);
  useEffect(() => {
    if (!busy) return;
    const timer = setInterval(() => setTick((t) => t + 1), 5000);
    return () => clearInterval(timer);
  }, [busy]);

  return (
    <section className="tm-block" aria-label="Phiên trên máy này">
      <h3 className="tm-grp">Phiên trên máy này</h3>
      {error && <p role="alert" className="tm-error">{error}</p>}
      {items?.length === 0 && <p className="tm-muted">Chưa có phiên nào của việc này trên máy này.</p>}
      {!items && !error && <p className="tm-muted">Đang tải phiên…</p>}
      <ul className="tm-cards">
        {items?.map((t) => {
          const trust = trustLabel(t.is_remote_run);
          return (
            <li key={t.thread_id} className="tm-card tm-thread">
              <div className="tm-threadinfo">
                <div className="tm-meta">
                  <b>{t.agent_id || "Mặc định"}</b>
                  <span className={`tm-pill ${trust.tone}`} title={trust.title}>{trust.text}</span>
                </div>
                <span className="tm-muted">{threadState(t)}</span>
              </div>
              <button type="button" className={`btn ${t.is_current ? "primary" : "tm-outline"}`} onClick={() => onOpenThread(t.thread_id)}>Mở phiên chạy</button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
