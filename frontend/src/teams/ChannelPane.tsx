import { type ReactNode, useState } from "react";
import type { RoomMember, RoomMessage } from "../api/rooms";
import { type Extras, MessageForm } from "./MessageForm";
import { MessageList } from "./MessageList";
import type { RoomEntry } from "./TeamsView";

interface Props {
  room: RoomEntry; hidden: boolean;
  /** true khi kênh này đang hiện trên màn hình. */
  active: boolean;
  messages: RoomMessage[];
  /** Mọi tin của phòng, để trích dẫn được cả tin ở kênh khác. */
  lookup: RoomMessage[];
  members: RoomMember[]; online: string[]; selfId: string; workspaceId?: string | null;
  placeholder: string; attach: boolean; note: string;
  actions: (m: RoomMessage) => ReactNode;
  onSend: (req: Extras & { body: string }) => Promise<void>;
  onCreateIssue: (args: string, extras: Extras) => Promise<void>;
}

/** Danh sách tin và ô soạn của một kênh; ẩn chứ không gỡ để giữ riêng nháp, ảnh, báo cáo, `@ping`, trích dẫn. */
export function ChannelPane({ room, hidden, active, messages, lookup, members, online, selfId, workspaceId, placeholder, attach, note, actions, onSend, onCreateIssue }: Props) {
  const [replyTo, setReplyTo] = useState<RoomMessage>();
  return (
    <div className="tm-fill" hidden={hidden}>
      <MessageList active={active} messages={messages} lookup={lookup} members={members} base={room.hostUrl || location.origin} room={room}
        empty="Chưa có tin nhắn trong kênh này." onReply={setReplyTo} actions={actions} />
      {note && <p role="status" className="tm-flash">{note}</p>}
      <MessageForm workspaceId={workspaceId} placeholder={placeholder} members={members} online={online} selfId={selfId}
        replyTo={replyTo} onCancelReply={() => setReplyTo(undefined)}
        room={room} enableAttachments={attach} enableCommands onCreateIssue={onCreateIssue} onSend={onSend} />
    </div>
  );
}
