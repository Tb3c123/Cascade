import { useEffect, useState } from "react";
import { roomApi } from "../../api/roomIssues";
import { type RoomMessage, type RoomSnapshot, type RoomWsEvent, errorText, sendMessage } from "../../api/rooms";
import { composerMembers } from "../ai/model";
import { MessageForm } from "../MessageForm";
import { MessageList } from "../MessageList";
import { channelLabel, defaultChannelId } from "../channelModel";
import type { RoomEntry } from "../TeamsView";

interface Props {
  room: RoomEntry; issueId: string; code: string; comments: RoomMessage[]; snap: RoomSnapshot; selfId: string;
  live: boolean; workspaceId?: string | null; apply: (ev: RoomWsEvent) => void;
}

export function IssueComments({ room, issueId, code, comments, snap, selfId, live, workspaceId, apply }: Props) {
  const [error, setError] = useState("");
  const [note, setNote] = useState("");
  const add = (comment: RoomMessage) => apply({ type: "comment_created", issue_id: issueId, comment });
  // biome-ignore lint/correctness/useExhaustiveDependencies: tải lại khi đổi Issue hoặc nối lại mạng.
  useEffect(() => {
    let alive = true;
    roomApi.listComments(room, issueId)
      .then((list) => { if (alive) { list.forEach(add); setError(""); } })
      .catch((e) => { if (alive) setError(errorText(e)); });
    return () => { alive = false; };
  }, [room.roomId, issueId, live]);

  return (
    <section className="tm-block" aria-label="Bình luận">
      <h3 className="tm-grp">Bình luận ({comments.length})</h3>
      {error && <p role="alert" className="tm-error">{error}</p>}
      <MessageList messages={comments} members={snap.members} base={room.hostUrl || location.origin} empty="Chưa có bình luận." />
      {note && <p role="status" className="tm-note">{note}</p>}
      <MessageForm workspaceId={workspaceId} placeholder="Viết bình luận… (gõ @ để ping một máy)"
        members={composerMembers(snap)} online={snap.online_member_ids} selfId={selfId} onSend={async ({ target_member_id, reply_to_id: _, ...req }) => {
          setNote("");
          add(await roomApi.addComment(room, issueId, req));
          if (!target_member_id) return;
          // Bình luận không mang được ping: gửi thêm tin ping vào kênh của Issue. Lỗi ở đây không gửi lại bình luận.
          try {
            const message = await sendMessage(room, { channel_id: snap.issues?.find((i) => i.id === issueId)?.channel_id || defaultChannelId(snap.channels), body: `[${code}] ${req.body}`.slice(0, 20000), target_member_id });
            apply({ type: "message_created", message });
            const sentTo = snap.channels.find((c) => c.id === message.channel_id);
            setNote(`Đã gửi bình luận và ping máy trong ${sentTo ? channelLabel(sentTo.name) : "Chat chung"}.`);
          } catch (e) {
            setNote(`Đã gửi bình luận nhưng chưa ping được: ${errorText(e)}`);
          }
        }} />
    </section>
  );
}
