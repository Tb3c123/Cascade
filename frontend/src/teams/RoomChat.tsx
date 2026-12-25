import { useEffect, useRef } from "react";
import type { RoomChannelItem, RoomSnapshot, RoomWsEvent } from "../api/rooms";
import { InviteBar } from "./InviteBar";
import { MessageForm } from "./MessageForm";
import { initial, safeLink, vnClock } from "./roomEvents";
import type { RoomEntry } from "./TeamsView";

interface Props { room: RoomEntry; snap: RoomSnapshot; channel: RoomChannelItem; workspaceId?: string | null; apply: (ev: RoomWsEvent) => void }

export function RoomChat({ room, snap, channel, workspaceId, apply }: Props) {
  const end = useRef<HTMLLIElement>(null);
  const messages = snap.messages.filter((m) => m.channel_id === channel.id);
  const lastId = messages[messages.length - 1]?.id;
  // biome-ignore lint/correctness/useExhaustiveDependencies: cuộn khi có tin mới hoặc đổi kênh.
  useEffect(() => { end.current?.scrollIntoView({ block: "nearest" }); }, [lastId, channel.id]);
  const hostRoles = new Set(snap.members.filter((m) => m.role === "host").map((m) => m.id));
  return (
    <div className="tm-main">
      <div className="tm-top">
        <b>{channel.name.startsWith("#") ? channel.name : `# ${channel.name}`}</b>
        {!room.joinedId && <InviteBar room={snap.room} />}
      </div>
      <ul className="tm-msgs" aria-live="polite">
        {messages.length === 0 && <li className="tm-muted">Chưa có tin nhắn trong kênh này.</li>}
        {messages.map((m) => {
          const report = safeLink(m.report_url, room.hostUrl || location.origin);
          return (
            <li key={m.id} className="tm-msg">
              <span className={`tm-av${hostRoles.has(m.member_id) ? " host" : ""}`} aria-hidden="true">{initial(m.sender_name)}</span>
              <div>
                <div className="tm-meta"><b>{m.sender_name}</b><span className="tm-chip">{m.device_label}</span><time>{vnClock(m.created_at)}</time></div>
                <p>{m.body}</p>
                {(m.branch || report) && (
                  <div className="tm-meta">
                    {m.branch && <code className="tm-chip">⎇ {m.branch}</code>}
                    {report && <a href={report} target="_blank" rel="noopener noreferrer">Xem báo cáo</a>}
                  </div>
                )}
              </div>
            </li>
          );
        })}
        <li ref={end} aria-hidden="true" />
      </ul>
      <MessageForm key={channel.id} room={room} channelId={channel.id} workspaceId={workspaceId} apply={apply} />
    </div>
  );
}
