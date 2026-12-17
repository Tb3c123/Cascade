import { useEffect, useRef } from "react";
import { type MessageRow, readWorkspaceFile } from "../api";
import { extractHtmlReports } from "../shared/fileRefs";

const SLACK_SECS = 2;

/** Lượt trả lời vừa xong thì mở báo cáo `.ai/*.html` được ghi trong chính lượt đó; chỉ nhắc tên tệp cũ thì không mở. */
export function useAutoOpenArtifact(
  messages: MessageRow[],
  streamingMsgId: string | null,
  workspaceId: string | null | undefined,
  onOpen: (path: string) => void,
) {
  const streaming = useRef<string | null>(null);
  const shown = useRef(messages);
  shown.current = messages;

  useEffect(() => {
    const finished = streaming.current;
    streaming.current = streamingMsgId;
    if (!finished || streamingMsgId) return;
    // Không còn tin nhắn này nghĩa là người dùng đã chuyển sang hội thoại khác.
    const msg = shown.current.find((m) => m.id === finished);
    const paths = msg ? extractHtmlReports(msg.content) : [];
    if (!msg || !paths.length) return;
    const turnSecs = Date.now() / 1000 - msg.created_at + SLACK_SECS;
    const ages = paths.map((path) =>
      readWorkspaceFile(path, workspaceId).then(
        (f) => ({ path, age: f.age_secs }),
        () => null,
      ),
    );
    void Promise.all(ages).then((files) => {
      const fresh = files
        .filter((f) => f !== null && f.age <= turnSecs)
        .sort((a, b) => (a?.age ?? 0) - (b?.age ?? 0))[0];
      if (fresh && shown.current.some((m) => m.id === finished)) onOpen(fresh.path);
    });
  }, [streamingMsgId, workspaceId, onOpen]);
}
