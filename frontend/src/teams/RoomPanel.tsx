import { type ReactNode, useEffect, useMemo, useState } from "react";
import type { LocalProject } from "../api/roomProjects";
import type { WorkspaceInfo } from "../api/types";
import type { Viewing } from "../notifications/notificationModel";
import { AiControlBar } from "./ai/AiControlBar";
import { useAiPolicy } from "./ai/useAiPolicy";
import { RoomChat } from "./RoomChat";
import { RoomNodesPane } from "./RoomNodesPane";
import { RoomSidebar } from "./RoomSidebar";
import { RoomTabs, type Section } from "./RoomTabs";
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
import type { RoomFocus } from "./useRoomRequest";

interface Props {
  room: RoomEntry; workspaces: WorkspaceInfo[]; localProjects: LocalProject[]; groupLabel: string;
  onLocalChange: () => void; picker: ReactNode; sideOpen: boolean; onRemove: () => void; onOpenThread: (id: string) => void;
  focus: RoomFocus | null; onView: (room: Viewing["room"]) => void;
}

/** Một phòng: sidebar chọn phòng, thanh 3 tab và nội dung của tab đang chọn. */
export function RoomPanel({ room, workspaces, localProjects, groupLabel, onLocalChange, picker, sideOpen, onRemove, onOpenThread, focus, onView }: Props) {
  const { snap, live, error, apply } = useRoom(room);
  const [section, setSection] = useState<Section>("general");
  const [issueId, setIssueId] = useState("");
  const [channelId, setChannelId] = useState("");
  // biome-ignore lint/correctness/useExhaustiveDependencies: chỉ chạy khi có yêu cầu mở mới.
  useEffect(() => {
    if (!focus) return;
    setSection(focus.issueId ? "issues" : "general");
    setIssueId(focus.issueId ?? "");
  }, [focus?.nonce]);
  // Báo cho chuông biết đang đứng ở kênh hay Issue nào.
  useEffect(() => {
    const at = { hostUrl: room.hostUrl, roomId: room.roomId };
    if (section === "general" && channelId) onView({ ...at, channelId });
    else onView(section === "issues" && issueId ? { ...at, issueId } : null);
    return () => onView(null);
  }, [room.hostUrl, room.roomId, section, channelId, issueId, onView]);
  // Lấy từ danh sách phòng (Host lẫn Member) để đổi ngay sau khi clone/liên kết.
  const workspaceId = room.localWorkspaceId;
  const kanboardProjectId = workspaces.find((w) => w.id === workspaceId)?.kanboard_project_id ?? 0;
  const items = inboxItems(snap?.issues ?? [], snap?.runs ?? []);
  const peer = usePeerInbox();
  const policy = useAiPolicy();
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
    if (section === "nodes") return <RoomNodesPane room={room} snap={snap} localProjects={localProjects} workspaces={workspaces} apply={apply} onLocalChange={onLocalChange} policy={policy} />;
    if (!snap.issues) return <p role="status" className="tm-empty">Máy Host đang chạy bản cũ, chưa có Issue. Hãy cập nhật Cascade trên máy Host.</p>;
    return issue
      ? <IssueDetail key={issue.id} room={room} snap={snap} issue={issue} localProjects={localProjects} live={live} selfId={selfId} workspaces={workspaces} workspaceId={workspaceId} apply={apply} onBack={() => setIssueId("")} onOpenNodes={() => { setIssueId(""); setSection("nodes"); }} onOpenThread={onOpenThread} />
      : <IssueBoard snap={snap} kanboardProjectId={kanboardProjectId} {...alerts} />;
  };

  return <>
    {error && <p role="alert" className="tm-error">{error}</p>}
    <div className="tm-body">
      <RoomSidebar room={room} picker={picker} status={status} open={sideOpen} groupLabel={groupLabel} onLocalChange={onLocalChange} onRemove={onRemove} />
      <div className="tm-main">
        <RoomTabs name={room.name} status={status} live={live} section={section}
          badges={{ general: pings.length, issues: inboxBadge(items, peer.pending) }}
          onSection={(s) => { setSection(s); setIssueId(""); }} />
        <AiControlBar room={room} halted={snap?.room.ai_halted_at} haltedBy={snap?.room.ai_halted_by} policy={policy} apply={apply} />
        {/* Chat luôn gắn sẵn, chỉ ẩn đi, để đổi tab không mất tin đang soạn. */}
        {snap && (
          <div id="tm-panel-general" role="tabpanel" aria-labelledby="tm-tab-general" className="tm-fill" hidden={section !== "general"}>
            <RoomChat room={room} snap={snap} active={section === "general"} selfId={selfId} workspaces={workspaces} workspaceId={workspaceId} apply={apply} onOpenThread={onOpenThread} focus={focus} onChannel={setChannelId} />
          </div>
        )}
        {(!snap || section !== "general") && (
          <div id={`tm-panel-${section}`} role="tabpanel" aria-labelledby={`tm-tab-${section}`} className="tm-fill">{body()}</div>
        )}
      </div>
    </div>
  </>;
}
