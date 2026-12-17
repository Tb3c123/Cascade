import { useEffect, useRef } from "react";

const AI_HTML = /\.ai\/[\w./-]*\.html?\b/i;

/** Khi một lượt trả lời vừa kết thúc mà có nhắc tới `.ai/*.html`, mở ngay tab phải để xem. */
export function useAutoOpenArtifact(
  messages: Array<{ role: string; content: string }>,
  streamingMsgId: string | null,
  onOpen: (path: string) => void,
) {
  const wasStreaming = useRef(false);
  useEffect(() => {
    const finished = wasStreaming.current && !streamingMsgId;
    wasStreaming.current = !!streamingMsgId;
    if (!finished) return;
    const last = [...messages].reverse().find((m) => m.role === "assistant");
    const hit = last && AI_HTML.exec(last.content);
    if (hit) onOpen(hit[0]);
  }, [messages, streamingMsgId, onOpen]);
}
