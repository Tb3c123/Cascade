import { useState } from "react";
import { ApiError } from "../api/client";
import { roomApi } from "../api/roomIssues";
import { type RoomMessage, type RoomSnapshot, type RoomWsEvent, errorText, sendMessage } from "../api/rooms";
import type { WorkspaceInfo } from "../api/types";
import { type Extras, MessageForm } from "./MessageForm";
import { MessageList } from "./MessageList";
import { PingRunner } from "./PingRunner";
import type { RoomEntry } from "./TeamsView";
import { commandIssue } from "./chatCommand";

interface Props {
  room: RoomEntry; snap: RoomSnapshot; active: boolean; selfId: string; workspaces: WorkspaceInfo[]; workspaceId?: string | null;
  apply: (ev: RoomWsEvent) => void; onOpenThread: (id: string) => void;
}

/** Chat chung đa máy: 1 kênh duy nhất, `@ping` đích danh, ảnh đính kèm, `/viec` tạo Issue, tự làm tin ping máy mình. */
export function RoomChat({ room, snap, active, selfId, workspaces, workspaceId, apply, onOpenThread }: Props) {
  const [replyTo, setReplyTo] = useState<RoomMessage>();
  const [note, setNote] = useState("");
  const channelId = snap.channels[0]?.id ?? "";
  const git = { git_repo_url: snap.room.git_repo_url ?? "", git_base_branch: snap.room.git_base_branch ?? "", git_push_mode: snap.room.git_push_mode ?? "branch" };
  const messages = snap.messages.filter((m) => !m.issue_id);
  const attach = !!snap.features?.includes("attachments");
  // Màn hẹp: gợi ý ngắn để không bị cắt cụt trong ô một hàng.
  const hint = window.matchMedia("(max-width: 768px)").matches ? "Nhắn… (@ hoặc /viec)" : `Nhắn cả phòng… (@ ping máy, /viec tạo việc${attach ? ", dán ảnh Ctrl+V" : ""})`;

  const post = async (req: Extras & { body: string }) => {
    setNote("");
    apply({ type: "message_created", message: await sendMessage(room, { ...req, channel_id: channelId }) });
  };
  const createIssue = async (args: string, { target_member_id, ...extras }: Extras) => {
    if (!snap.issues) throw new ApiError(0, "old_host", "Máy Host đang chạy bản cũ, chưa có Bảng việc.");
    const target = snap.members.find((m) => m.id === target_member_id);
    const draft = commandIssue(args, target?.display_name, snap.messages.find((m) => m.id === extras.reply_to_id));
    const issue = await roomApi.createIssue(room, { ...draft, status: "todo", branch: extras.branch, assignee_member_id: target?.id, assignee_label: target?.display_name });
    apply({ type: "issue_upserted", issue });
    // Issue đã tạo: lỗi gửi thông báo không được ném ra, để người dùng không gửi lại rồi sinh việc trùng.
    try {
      await post({ ...extras, body: `Đã tạo việc ${issue.code}: ${issue.title}` });
    } catch (e) {
      setNote(`Đã tạo việc ${issue.code} nhưng chưa gửi được tin thông báo: ${errorText(e)}`);
    }
  };

  return (
    <div className="tm-fill">
      <MessageList active={active} messages={messages} members={snap.members} base={room.hostUrl || location.origin} room={room} empty="Chưa có tin nhắn trong kênh này." onReply={setReplyTo}
        actions={(m) => !!selfId && m.target_member_id === selfId && m.member_id !== selfId && (
          <PingRunner room={room} messageId={m.id} body={m.body} git={git} status={m.ping_status} workspaces={workspaces} workspaceId={workspaceId} onOpenThread={onOpenThread} />
        )} />
      {note && <p role="status" className="tm-flash">{note}</p>}
      <MessageForm key={room.roomId} workspaceId={workspaceId} placeholder={hint}
        members={snap.members} online={snap.online_member_ids} selfId={selfId} replyTo={replyTo} onCancelReply={() => setReplyTo(undefined)}
        room={room} enableAttachments={attach} enableCommands onCreateIssue={createIssue} onSend={post} />
    </div>
  );
}
