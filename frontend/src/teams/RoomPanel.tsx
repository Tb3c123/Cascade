import { type ReactNode, useState } from "react";
import type { WorkspaceInfo } from "../api/types";
import { RoomChat } from "./RoomChat";
import { RoomSidebar, type Section } from "./RoomSidebar";
import type { RoomEntry } from "./TeamsView";
import { RoomAgentsPane } from "./agents/RoomAgentsPane";
import { IssueBoard } from "./issues/IssueBoard";
import { IssueDetail } from "./issues/IssueDetail";
import { RoomInbox } from "./issues/RoomInbox";
import { inboxItems } from "./issues/issueModel";
import { inboxBadge } from "./issues/peer/peerModel";
import { usePeerInbox } from "./issues/peer/usePeerInbox";
import { useRoom } from "./useRoom";

interface Props { room: RoomEntry; workspaces: WorkspaceInfo[]; picker: ReactNode; onRemove: () => void; onOpenThread: (id: string) => void }

/** Một phòng: thanh bên 4 phân khu và nội dung của phân khu đang chọn. */
export function RoomPanel({ room, workspaces, picker, onRemove, onOpenThread }: Props) {
  const { snap, live, error, apply } = useRoom(room);
  const [section, setSection] = useState<Section>("issues");
  const [issueId, setIssueId] = useState("");
  const workspaceId = room.joinedId ? room.localWorkspaceId : snap?.room.workspace_id;
  const kanboardProjectId = workspaces.find((w) => w.id === workspaceId)?.kanboard_project_id ?? 0;
  const items = inboxItems(snap?.issues ?? [], snap?.runs ?? []);
  const peer = usePeerInbox();
  const inboxCount = inboxBadge(items, peer.pending);
  const issue = snap?.issues?.find((i) => i.id === issueId);
  const open = (id: string) => { setIssueId(id); setSection("issues"); };
  const status = live ? `${snap?.online_member_ids.length ?? 0} máy đang nối` : "đang nối lại…";

  const body = () => {
    // Hộp việc là dữ liệu cục bộ: vẫn mở được khi phòng đang tải hoặc Host mất kết nối.
    if (section === "inbox") return <RoomInbox room={room} items={items} count={inboxCount} peer={peer} workspaces={workspaces} apply={apply} onOpen={open} onOpenThread={onOpenThread} />;
    if (!snap) return <p role="status" className="tm-empty">{error ? "Không mở được phòng." : "Đang tải phòng…"}</p>;
    if (section === "general") return <RoomChat room={room} snap={snap} workspaceId={workspaceId} apply={apply} />;
    if (section === "agents") return <RoomAgentsPane room={room} snap={snap} workspaces={workspaces} apply={apply} />;
    if (!snap.issues) return <p role="status" className="tm-empty">Máy Host đang chạy bản cũ, chưa có Issue. Hãy cập nhật Cascade trên máy Host.</p>;
    return issue
      ? <IssueDetail room={room} snap={snap} issue={issue} live={live} workspaceId={workspaceId} apply={apply} onBack={() => setIssueId("")} onOpenThread={onOpenThread} />
      : <IssueBoard room={room} snap={snap} kanboardProjectId={kanboardProjectId} apply={apply} onOpen={open} />;
  };

  return <>
    {error && <p role="alert" className="tm-error">{error}</p>}
    <div className="tm-body">
      <RoomSidebar room={room} picker={picker} status={status} section={section} inbox={inboxCount} onRemove={onRemove}
        onSection={(s) => { setSection(s); setIssueId(""); }} />
      <div className="tm-main">{body()}</div>
    </div>
  </>;
}
