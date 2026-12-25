import { type InboxItem, roomApi } from "../../api/roomIssues";
import type { RoomWsEvent } from "../../api/rooms";
import type { WorkspaceInfo } from "../../api/types";
import type { RoomEntry } from "../TeamsView";
import { useAction } from "../useAction";
import { PeerApprovalList } from "./PeerApprovalList";
import type { PeerInbox } from "./peer/usePeerInbox";

const KIND: Record<InboxItem["kind"], string> = { in_review: "Chờ duyệt", run_queued: "Lượt đang chờ", run_failed: "Lượt chạy lỗi" };

export interface AlertProps {
  room: RoomEntry; items: InboxItem[]; peer: PeerInbox; workspaces: WorkspaceInfo[];
  apply: (ev: RoomWsEvent) => void; onOpen: (id: string) => void; onOpenThread: (id: string) => void;
}

/** Banner đầu Bảng việc: việc Peer chờ duyệt, Issue chờ duyệt và lượt chạy lỗi. */
export function BoardAlerts({ room, items, peer, workspaces, apply, onOpen, onOpenThread }: AlertProps) {
  const { busy, error, run } = useAction();
  if (items.length === 0 && peer.pending.length === 0 && peer.approved.length === 0 && !peer.error) return null;
  return (
    <div className="tm-alerts">
      <PeerApprovalList room={room} workspaces={workspaces} peer={peer} onOpenThread={onOpenThread} />
      {error && <p role="alert" className="tm-error">{error}</p>}
      <ul className="tm-cards">
        {items.map((i) => (
          <li key={`${i.kind}:${i.issue_id}:${i.run_id ?? ""}`} className={`tm-alert ${i.kind}`}>
            <span className="tm-code-id">{i.issue_code}</span><span className="tm-chip">{KIND[i.kind]}</span>
            <span className="tm-grow" title={i.summary}>{i.issue_title}</span>
            <button type="button" className="btn tm-outline" onClick={() => onOpen(i.issue_id)}>Xem</button>
            {i.kind === "in_review" && (
              <button type="button" className="btn primary" disabled={busy}
                onClick={() => void run(async () => apply({ type: "issue_upserted", issue: await roomApi.updateIssue(room, i.issue_id, { status: "done" }) }))}>Duyệt → Done</button>
            )}
          </li>
        ))}
      </ul>
    </div>
  );
}
