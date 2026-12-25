import { type InboxItem, roomApi } from "../../api/roomIssues";
import type { RoomTarget, RoomWsEvent } from "../../api/rooms";
import { vnClock } from "../roomEvents";
import { useAction } from "../useAction";

const KIND: Record<InboxItem["kind"], string> = { in_review: "Chờ duyệt", run_queued: "Lượt đang chờ", run_failed: "Lượt chạy lỗi" };

export function RoomInbox({ room, items, apply, onOpen }: { room: RoomTarget; items: InboxItem[]; apply: (ev: RoomWsEvent) => void; onOpen: (id: string) => void }) {
  const { busy, error, run } = useAction();
  return (
    <div className="tm-fill">
      <div className="tm-top"><b>Inbox · Cần xử lý ({items.length})</b></div>
      {error && <p role="alert" className="tm-error">{error}</p>}
      <div className="tm-scroll">
        {items.length === 0 && <p className="tm-muted">Không có việc nào cần xử lý.</p>}
        <ul className="tm-cards">
          {items.map((i) => (
            <li key={`${i.kind}:${i.issue_id}:${i.run_id ?? ""}`} className={`tm-card ${i.kind}`}>
              <div className="tm-meta"><span className="tm-code-id">{i.issue_code}</span><span className="tm-chip">{KIND[i.kind]}</span><time>{vnClock(i.updated_at)}</time></div>
              <b>{i.issue_title}</b>
              {i.summary && <p className="tm-note">{i.summary}</p>}
              <div className="tm-meta">
                <button type="button" className="btn tm-outline" onClick={() => onOpen(i.issue_id)}>Xem</button>
                {i.kind === "in_review" && (
                  <button type="button" className="btn primary" disabled={busy}
                    onClick={() => void run(async () => apply({ type: "issue_upserted", issue: await roomApi.updateIssue(room, i.issue_id, { status: "done" }) }))}>Duyệt → Done</button>
                )}
              </div>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
