import { useEffect, useState } from "react";
import { roomApi } from "../../api/roomIssues";
import { type RoomMember, type RoomMessage, type RoomWsEvent, errorText } from "../../api/rooms";
import { MessageForm } from "../MessageForm";
import { MessageList } from "../MessageList";
import type { RoomEntry } from "../TeamsView";

interface Props { room: RoomEntry; issueId: string; comments: RoomMessage[]; members: RoomMember[]; live: boolean; workspaceId?: string | null; apply: (ev: RoomWsEvent) => void }

export function IssueComments({ room, issueId, comments, members, live, workspaceId, apply }: Props) {
  const [error, setError] = useState("");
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
      <MessageForm workspaceId={workspaceId} placeholder="Viết bình luận…" onSend={async (req) => add(await roomApi.addComment(room, issueId, req))} />
    </section>
  );
}
