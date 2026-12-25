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

/** Chat chung đa máy: `@ping` đích danh, trả lời trích dẫn, tự làm tin ping máy mình. */
export function RoomChat({ room, snap, selfId, workspaces, workspaceId, apply, onOpenThread }: Props) {
  const [channelId, setChannelId] = useState("");
  const [replyTo, setReplyTo] = useState<RoomMessage>();
  const channel = snap.channels.find((c) => c.id === channelId) ?? snap.channels[0];
  if (!channel) return <p className="tm-muted tm-pad">Phòng chưa có kênh trao đổi.</p>;
  const messages = snap.messages.filter((m) => m.channel_id === channel.id && !m.issue_id);
  return (
    <div className="tm-fill">
      <div className="tm-top">
        <b># Chat chung ({snap.members.length} máy)</b>
        {snap.channels.length > 1 && (
          <select aria-label="Kênh" value={channel.id} onChange={(e) => { setChannelId(e.target.value); setReplyTo(undefined); }}>
            {snap.channels.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
          </select>
        )}
      </div>
      <MessageList messages={messages} members={snap.members} base={room.hostUrl || location.origin} empty="Chưa có tin nhắn trong kênh này." onReply={setReplyTo}
        actions={(m) => !!selfId && m.target_member_id === selfId && m.member_id !== selfId && (
          <PingRunner room={room} messageId={m.id} status={m.ping_status} workspaces={workspaces} workspaceId={workspaceId} onOpenThread={onOpenThread} />
        )} />
      <MessageForm key={channel.id} workspaceId={workspaceId} placeholder="Nhắn cả phòng… (gõ @ để ping một máy)"
        members={snap.members} online={snap.online_member_ids} selfId={selfId} replyTo={replyTo} onCancelReply={() => setReplyTo(undefined)}
        onSend={async (req) => apply({ type: "message_created", message: await sendMessage(room, { ...req, channel_id: channel.id }) })} />
    </div>
  );
}
