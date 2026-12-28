import { type ReactNode, useMemo, useState } from "react";
import type { LocalProject } from "../api/roomProjects";
import type { WorkspaceInfo } from "../api/types";
import { RoomChat } from "./RoomChat";
import { RoomNodesPane } from "./RoomNodesPane";
import { RoomSidebar, type Section } from "./RoomSidebar";
import type { RoomEntry } from "./TeamsView";
import { IssueBoard } from "./issues/IssueBoard";
import { IssueDetail } from "./issues/IssueDetail";
import { PeerApprovalList } from "./issues/PeerApprovalList";
import { inboxItems } from "./issues/issueModel";
import { inboxBadge } from "./issues/peer/peerModel";
import { usePeerInbox } from "./issues/peer/usePeerInbox";
import { pendingPings, selfMemberId } from "./pingModel";
import { usePingAck } from "./usePingAck";
import { useRoom } from "./useRoom";

interface Props {
  room: RoomEntry; workspaces: WorkspaceInfo[]; localProjects: LocalProject[]; groupLabel: string;
  onLocalChange: () => void; picker: ReactNode; onRemove: () => void; onOpenThread: (id: string) => void;
}

/** Một phòng: thanh bên 3 mục và nội dung của mục đang chọn. */
export function RoomPanel({ room, workspaces, localProjects, groupLabel, onLocalChange, picker, onRemove, onOpenThread }: Props) {
  const { snap, live, error, apply } = useRoom(room);
  const [section, setSection] = useState<Section>("general");
  const [issueId, setIssueId] = useState("");
  const workspaceId = room.joinedId ? room.localWorkspaceId : snap?.room.workspace_id;
  const kanboardProjectId = workspaces.find((w) => w.id === workspaceId)?.kanboard_project_id ?? 0;
  const items = inboxItems(snap?.issues ?? [], snap?.runs ?? []);
  const peer = usePeerInbox();
  const selfId = selfMemberId(snap?.members ?? [], room.memberId);
  const pings = useMemo(() => pendingPings(snap?.messages ?? [], selfId), [snap?.messages, selfId]);
  usePingAck(room, pings, apply);
  const issue = snap?.issues?.find((i) => i.id === issueId);
  const open = (id: string) => { setIssueId(id); setSection("issues"); };
  const status = live ? `${snap?.online_member_ids.length ?? 0} máy đang nối` : "đang nối lại…";
  const alerts = { room, items, peer, workspaces, apply, onOpen: open, onOpenThread };

  const body = () => {
    // Việc Peer chờ duyệt là dữ liệu cục bộ: vẫn mở được khi phòng đang tải hoặc Host mất kết nối.
    if (!snap) {
      if (section === "issues") return <div className="tm-scroll"><PeerApprovalList room={room} workspaces={workspaces} peer={peer} onOpenThread={onOpenThread} /></div>;
      return <p role="status" className="tm-empty">{error ? "Không mở được phòng." : "Đang tải phòng…"}</p>;
    }
    if (section === "general") return <RoomChat room={room} snap={snap} selfId={selfId} workspaces={workspaces} workspaceId={workspaceId} apply={apply} onOpenThread={onOpenThread} />;
    if (section === "nodes") return <RoomNodesPane room={room} snap={snap} localProjects={localProjects} workspaces={workspaces} apply={apply} onLocalChange={onLocalChange} />;
    if (!snap.issues) return <p role="status" className="tm-empty">Máy Host đang chạy bản cũ, chưa có Issue. Hãy cập nhật Cascade trên máy Host.</p>;
    return issue
      ? <IssueDetail key={issue.id} room={room} snap={snap} issue={issue} localProjects={localProjects} live={live} selfId={selfId} workspaces={workspaces} workspaceId={workspaceId} apply={apply} onBack={() => setIssueId("")} onOpenNodes={() => { setIssueId(""); setSection("nodes"); }} onOpenThread={onOpenThread} />
      : <IssueBoard snap={snap} kanboardProjectId={kanboardProjectId} {...alerts} />;
  };

  return <>
    {error && <p role="alert" className="tm-error">{error}</p>}
    <div className="tm-body">
      <RoomSidebar room={room} picker={picker} status={status} section={section} groupLabel={groupLabel} onLocalChange={onLocalChange} onRemove={onRemove}
        badges={{ general: pings.length, issues: inboxBadge(items, peer.pending) }}
        onSection={(s) => { setSection(s); setIssueId(""); }} />
      <div className="tm-main">{body()}</div>
    </div>
  </>;
}
