import { type ReactNode, useState } from "react";
import type { WorkspaceInfo } from "../api/types";
import { RoomChat } from "./RoomChat";
import { RoomSidebar } from "./RoomSidebar";
import { RoomTasksPane } from "./RoomTasksPane";
import type { RoomEntry } from "./TeamsView";
import { useRoom } from "./useRoom";

const TABS = [["side", "Phòng"], ["chat", "Trò chuyện"], ["tasks", "Việc chung"]] as const;

/** Ba cột của một phòng; trên điện thoại chuyển bằng tab. */
export function RoomPanel({ room, workspaces, picker, onRemove }: { room: RoomEntry; workspaces: WorkspaceInfo[]; picker: ReactNode; onRemove: () => void }) {
  const { snap, live, error, apply } = useRoom(room);
  const [tab, setTab] = useState<(typeof TABS)[number][0]>("chat");
  const [channelId, setChannelId] = useState("");
  const channel = snap?.channels.find((c) => c.id === channelId) ?? snap?.channels[0];
  const workspaceId = room.joinedId ? room.localWorkspaceId : snap?.room.workspace_id;
  const kanboardProjectId = workspaces.find((w) => w.id === workspaceId)?.kanboard_project_id ?? 0;
  return <>
    <nav className="tm-tabs" aria-label="Khu vực trong phòng">
      {TABS.map(([id, label]) => <button type="button" key={id} aria-pressed={tab === id} onClick={() => setTab(id)}>{label}</button>)}
    </nav>
    {error && <p role="alert" className="tm-error">{error}</p>}
    <div className="tm-body" data-tab={tab}>
      <RoomSidebar room={room} picker={picker} snap={snap} live={live} channelId={channel?.id} onRemove={onRemove} apply={apply}
        onChannel={(id) => { setChannelId(id); setTab("chat"); }} />
      {snap && channel
        ? <RoomChat room={room} snap={snap} channel={channel} workspaceId={workspaceId} apply={apply} />
        : <div className="tm-main"><p role="status" className="tm-empty">{error ? "Không mở được phòng." : "Đang tải phòng…"}</p></div>}
      {snap && <RoomTasksPane room={room} snap={snap} kanboardProjectId={kanboardProjectId} apply={apply} />}
    </div>
  </>;
}
