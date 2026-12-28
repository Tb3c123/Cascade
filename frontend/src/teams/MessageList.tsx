import { type ReactNode, useEffect, useRef } from "react";
import type { RoomMember, RoomMessage, RoomTarget } from "../api/rooms";
import { MessageItem } from "./MessageItem";
import { aiRepliedIds } from "./pingModel";

interface Props {
  /** false khi danh sách đang bị ẩn (tab khác); hiện lại thì cuộn xuống cuối. */
  active?: boolean;
  messages: RoomMessage[]; members: RoomMember[]; base: string; empty: string;
  /** Có truyền thì mỗi tin có nút Trả lời. */
  onReply?: (m: RoomMessage) => void;
  actions?: (m: RoomMessage) => ReactNode;
  room?: RoomTarget;
  /** Nơi tra tin được trích dẫn khi `messages` chỉ là một phần (một kênh). */
  lookup?: RoomMessage[];
}

/** Danh sách tin nhắn, dùng cho kênh chat và bình luận Issue. */
export function MessageList({ active = true, messages, members, base, empty, onReply, actions, room, lookup = messages }: Props) {
  const end = useRef<HTMLLIElement>(null);
  const lastId = messages[messages.length - 1]?.id;
  // biome-ignore lint/correctness/useExhaustiveDependencies: cuộn khi có tin mới hoặc hiện lại.
  useEffect(() => { end.current?.scrollIntoView({ block: "nearest" }); }, [lastId, active]);
  const byId = new Map(lookup.map((m) => [m.id, m]));
  const byAi = aiRepliedIds(lookup);
  return (
    <ul className="tm-msgs" aria-live="polite">
      {messages.length === 0 && <li className="tm-muted">{empty}</li>}
      {messages.map((m) => (
        <MessageItem key={m.id} message={m} original={byId.get(m.reply_to_id ?? "")} members={members} base={base} onReply={onReply} actions={actions?.(m)} room={room} aiReplied={byAi.has(m.id)} />
      ))}
      <li ref={end} aria-hidden="true" />
    </ul>
  );
}
