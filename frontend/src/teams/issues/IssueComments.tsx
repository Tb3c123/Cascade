import { useEffect, useState } from "react";
import { type TeamAgent, roomApi } from "../../api/roomIssues";
import { type RoomMember, type RoomMessage, type RoomWsEvent, errorText } from "../../api/rooms";
import { MessageForm } from "../MessageForm";
import { MessageList } from "../MessageList";
import type { RoomEntry } from "../TeamsView";

interface Props { room: RoomEntry; issueId: string; comments: RoomMessage[]; members: RoomMember[]; agents: TeamAgent[]; live: boolean; workspaceId?: string | null; apply: (ev: RoomWsEvent) => void }

const wakeNote = (n: number) => n > 0
  ? `Đã đánh thức ${n} Agent chạy theo bình luận.`
  : "Đã gửi bình luận nhưng không đánh thức được Agent nào (Agent đang bận, đang tắt hoặc không thuộc máy bạn).";

export function IssueComments({ room, issueId, comments, members, agents, live, workspaceId, apply }: Props) {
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
      <MessageList messages={comments} members={members} base={room.hostUrl || location.origin} empty="Chưa có bình luận." />
      {note && <p role="status" className="tm-note">{note}</p>}
      <MessageForm workspaceId={workspaceId} placeholder="Viết bình luận… (gõ @ để gọi Agent)" agents={agents} onSend={async (req) => {
        setNote("");
        const { comment, triggered } = await roomApi.addComment(room, issueId, req);
        add(comment);
        // Host bản cũ không trả `triggered_run_ids` thì không báo gì.
        if (req.mention_agent_ids && triggered) setNote(wakeNote(triggered.length));
      }} />
    </section>
  );
}
