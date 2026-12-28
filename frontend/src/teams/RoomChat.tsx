import { useState } from "react";
import { type RoomMessage, type RoomSnapshot, type RoomWsEvent, sendMessage } from "../api/rooms";
import type { WorkspaceInfo } from "../api/types";
import { MessageForm } from "./MessageForm";
import { MessageList } from "./MessageList";
import { PingRunner } from "./PingRunner";
import type { RoomEntry } from "./TeamsView";

interface Props {
  room: RoomEntry; snap: RoomSnapshot; selfId: string; workspaces: WorkspaceInfo[]; workspaceId?: string | null;
  apply: (ev: RoomWsEvent) => void; onOpenThread: (id: string) => void;
}

/** Chat chung đa máy: 1 kênh duy nhất, `@ping` đích danh, trả lời trích dẫn, tự làm tin ping máy mình. */
export function RoomChat({ room, snap, selfId, workspaces, workspaceId, apply, onOpenThread }: Props) {
  const [replyTo, setReplyTo] = useState<RoomMessage>();
  const channelId = snap.channels[0]?.id ?? "";
  const git = { git_repo_url: snap.room.git_repo_url ?? "", git_base_branch: snap.room.git_base_branch ?? "", git_push_mode: snap.room.git_push_mode ?? "branch" };
  const messages = snap.messages.filter((m) => !m.issue_id);
  return (
    <div className="tm-fill">
      <div className="tm-top">
        <b>Chat chung ({snap.members.length} máy)</b>
      </div>
      <MessageList messages={messages} members={snap.members} base={room.hostUrl || location.origin} empty="Chưa có tin nhắn trong kênh này." onReply={setReplyTo}
        actions={(m) => !!selfId && m.target_member_id === selfId && m.member_id !== selfId && (
          <PingRunner room={room} messageId={m.id} body={m.body} git={git} status={m.ping_status} workspaces={workspaces} workspaceId={workspaceId} onOpenThread={onOpenThread} />
        )} />
      <MessageForm key={room.roomId} workspaceId={workspaceId} placeholder="Nhắn cả phòng… (gõ @ để ping một máy)"
        members={snap.members} online={snap.online_member_ids} selfId={selfId} replyTo={replyTo} onCancelReply={() => setReplyTo(undefined)}
        onSend={async (req) => apply({ type: "message_created", message: await sendMessage(room, { ...req, channel_id: channelId }) })} />
    </div>
  );
}
