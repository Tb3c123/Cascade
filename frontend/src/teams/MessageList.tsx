import { type ReactNode, useEffect, useRef } from "react";
import type { RoomMember, RoomMessage } from "../api/rooms";
import { MessageItem } from "./MessageItem";

interface Props {
  messages: RoomMessage[]; members: RoomMember[]; base: string; empty: string;
  /** Có truyền thì mỗi tin có nút Trả lời. */
  onReply?: (m: RoomMessage) => void;
  actions?: (m: RoomMessage) => ReactNode;
}

/** Danh sách tin nhắn, dùng cho kênh Chung và bình luận Issue. */
export function MessageList({ messages, members, base, empty, onReply, actions }: Props) {
  const end = useRef<HTMLLIElement>(null);
  const lastId = messages[messages.length - 1]?.id;
  // biome-ignore lint/correctness/useExhaustiveDependencies: cuộn khi có tin mới.
  useEffect(() => { end.current?.scrollIntoView({ block: "nearest" }); }, [lastId]);
  const byId = new Map(messages.map((m) => [m.id, m]));
  return (
    <ul className="tm-msgs" aria-live="polite">
      {messages.length === 0 && <li className="tm-muted">{empty}</li>}
      {messages.map((m) => (
        <MessageItem key={m.id} message={m} original={byId.get(m.reply_to_id ?? "")} members={members} base={base} onReply={onReply} actions={actions?.(m)} />
      ))}
      <li ref={end} aria-hidden="true" />
    </ul>
  );
}
