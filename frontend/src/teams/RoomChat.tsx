import { useState } from "react";
import { type RoomSnapshot, type RoomWsEvent, sendMessage } from "../api/rooms";
import { InviteBar } from "./InviteBar";
import { MessageForm } from "./MessageForm";
import { MessageList } from "./MessageList";
import type { RoomEntry } from "./TeamsView";

interface Props { room: RoomEntry; snap: RoomSnapshot; workspaceId?: string | null; apply: (ev: RoomWsEvent) => void }

/** Kênh Chung của phòng; phòng cũ có nhiều kênh vẫn chuyển được. */
export function RoomChat({ room, snap, workspaceId, apply }: Props) {
  const [channelId, setChannelId] = useState("");
  const channel = snap.channels.find((c) => c.id === channelId) ?? snap.channels[0];
  if (!channel) return <p className="tm-muted tm-pad">Phòng chưa có kênh trao đổi.</p>;
  const messages = snap.messages.filter((m) => m.channel_id === channel.id && !m.issue_id);
  return (
    <div className="tm-fill">
      <div className="tm-top">
        <b># Chung</b>
        {snap.channels.length > 1 && (
          <select aria-label="Kênh" value={channel.id} onChange={(e) => setChannelId(e.target.value)}>
            {snap.channels.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
          </select>
        )}
        {!room.joinedId && <InviteBar room={snap.room} />}
      </div>
      <MessageList messages={messages} members={snap.members} base={room.hostUrl || location.origin} empty="Chưa có tin nhắn trong kênh này." />
      <MessageForm key={channel.id} workspaceId={workspaceId} placeholder="Nhắn cả phòng…"
        onSend={async (req) => apply({ type: "message_created", message: await sendMessage(room, { ...req, channel_id: channel.id }) })} />
    </div>
  );
}
