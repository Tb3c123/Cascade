import { useState } from "react";
import { type ApprovePeerRunReq, type PeerInboxItem, approvePeerRun, dismissPeerRun } from "../../api/peerInbox";
import type { WorkspaceInfo } from "../../api/types";
import { useAction } from "../useAction";
import type { RoomEntry } from "../TeamsView";
import { peerForRoom, shortHash } from "./peer/peerModel";
import type { PeerInbox } from "./peer/usePeerInbox";

type Mode = NonNullable<ApprovePeerRunReq["execution_mode"]>;
const CLIS: ApprovePeerRunReq["cli"][] = ["claude", "codex", "agy"];
const MODES: Mode[] = ["plan", "edit", "auto"];

interface Props { room: RoomEntry; workspaces: WorkspaceInfo[]; peer: PeerInbox; onOpenThread: (id: string) => void }

function ApprovalCard({ item, initial, workspaces, peer }: { item: PeerInboxItem; initial: string; workspaces: WorkspaceInfo[]; peer: PeerInbox }) {
  const [workspaceId, setWorkspaceId] = useState(initial);
  const [cli, setCli] = useState<ApprovePeerRunReq["cli"]>("claude");
  const [mode, setMode] = useState<Mode>("plan");
  const { busy, error, run } = useAction();
  const chosen = workspaces.some((w) => w.id === workspaceId) ? workspaceId : "";

  const approve = () => void run(async () => {
    try {
      const res = await approvePeerRun(item.run_id, { workspace_id: chosen, cli, execution_mode: mode, content_hash: item.content_hash });
      peer.markApproved(item, res.thread_id);
    } finally {
      // Kể cả khi bị 409: tải lại để hiện nội dung mới cho người dùng xem lại.
      await peer.refresh();
    }
  });
  const dismiss = () => void run(async () => {
    await dismissPeerRun(item.run_id);
    peer.markDismissed(item.run_id);
  });

  return (
    <li className="tm-card peer">
      <div className="tm-meta">
        <span className="tm-code-id">{item.issue_code}</span>
        <span className="tm-chip">{item.room_name}</span>
        <span>Người gửi: {item.requested_by}</span>
        {item.branch && <code className="tm-chip">⎇ {item.branch}</code>}
      </div>
      <b>{item.title}</b>
      <p className="tm-desc tm-peer-desc">{item.description || "Không có mô tả."}</p>
      <p className="tm-muted">Mã kiểm chứng: <code title={item.content_hash}>{shortHash(item.content_hash)}</code> · nội dung được khóa theo mã băm này</p>
      <div className="tm-props">
        <label>Project cục bộ
          <select value={chosen} onChange={(e) => setWorkspaceId(e.target.value)}>
            <option value="">Chọn Project…</option>
            {workspaces.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
          </select>
        </label>
        <label>CLI
          <select value={cli} onChange={(e) => setCli(e.target.value as ApprovePeerRunReq["cli"])}>
            {CLIS.map((c) => <option key={c} value={c}>{c}</option>)}
          </select>
        </label>
        <label>Chế độ
          <select value={mode} onChange={(e) => setMode(e.target.value as Mode)}>
            {MODES.map((m) => <option key={m} value={m}>{m}</option>)}
          </select>
        </label>
      </div>
      {mode === "auto" && <p className="tm-warn">Chế độ Auto cho phép chạy lệnh cục bộ trên Project đã chọn (đã cắt token nội bộ &amp; thư mục shared).</p>}
      {error && <p role="alert" className="tm-error">{error}</p>}
      <div className="tm-meta">
        <button type="button" className="btn primary" disabled={busy || !chosen} onClick={approve}>Nhận &amp; Chạy trên máy này</button>
        <button type="button" className="btn tm-outline" disabled={busy} onClick={dismiss}>Bỏ qua</button>
      </div>
    </li>
  );
}

/** Việc từ máy Host đang chờ máy này duyệt nhận, và các việc vừa nhận. */
export function PeerApprovalList({ room, workspaces, peer, onOpenThread }: Props) {
  const pending = peerForRoom(peer.pending, room.joinedId);
  const approved = peer.approved.filter((a) => peerForRoom([a.item], room.joinedId).length > 0);
  const elsewhere = peer.pending.length - pending.length;
  return (
    <section className="tm-block" aria-label="Việc chờ máy này duyệt nhận">
      {peer.error && <p role="alert" className="tm-error">Không tải được hộp việc Peer: {peer.error}</p>}
      {pending.length > 0 && <h3 className="tm-grp">Chờ máy bạn duyệt nhận ({pending.length})</h3>}
      <ul className="tm-cards">
        {pending.map((i) => (
          <ApprovalCard key={i.run_id} item={i} peer={peer} workspaces={workspaces}
            initial={room.joinedId === i.joined_room_id ? (room.localWorkspaceId ?? "") : ""} />
        ))}
        {approved.map(({ item, threadId }) => (
          <li key={item.run_id} className="tm-card">
            <div className="tm-meta"><span className="tm-code-id">{item.issue_code}</span><span className="tm-chip">Đã nhận</span><b>{item.title}</b></div>
            <div className="tm-meta"><button type="button" className="btn tm-outline" onClick={() => onOpenThread(threadId)}>Mở phiên chạy</button></div>
          </li>
        ))}
      </ul>
      {elsewhere > 0 && <p className="tm-muted">Còn {elsewhere} việc chờ duyệt ở phòng khác, hãy chuyển phòng để xem.</p>}
    </section>
  );
}
