import { useEffect, useRef } from "react";
import type { RoomMember, RoomMessage } from "../api/rooms";
import { initial, safeLink, vnClock } from "./roomEvents";

/** Danh sách tin nhắn, dùng cho kênh Chung và bình luận Issue. */
export function MessageList({ messages, members, base, empty }: { messages: RoomMessage[]; members: RoomMember[]; base: string; empty: string }) {
  const end = useRef<HTMLLIElement>(null);
  const lastId = messages[messages.length - 1]?.id;
  // biome-ignore lint/correctness/useExhaustiveDependencies: cuộn khi có tin mới.
  useEffect(() => { end.current?.scrollIntoView({ block: "nearest" }); }, [lastId]);
  const hosts = new Set(members.filter((m) => m.role === "host").map((m) => m.id));
  return (
    <ul className="tm-msgs" aria-live="polite">
      {messages.length === 0 && <li className="tm-muted">{empty}</li>}
      {messages.map((m) => {
        const report = safeLink(m.report_url, base);
        return (
          <li key={m.id} className="tm-msg">
            <span className={`tm-av${hosts.has(m.member_id) ? " host" : ""}`} aria-hidden="true">{initial(m.sender_name)}</span>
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
  );
}
