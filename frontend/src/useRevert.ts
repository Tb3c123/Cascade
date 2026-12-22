import { revertThreadMessages } from "./api";

interface Chat {
  streamingMsgId: string | null;
  stop: () => Promise<unknown>;
  loadMessages: (id: string) => Promise<unknown>;
}

/** Revert: dừng CLI đang chạy, xóa từ tin nhắn đó trở đi, rồi trả đoạn chat về thanh nhập để sửa và gửi lại. */
export function useRevert(
  chat: Chat,
  threadId: string | null,
  perform: (job: Promise<unknown>) => unknown,
  inject: (text: string) => void,
  refreshSessions: () => void,
) {
  return (seq: number, restoreGit: boolean, content: string) => {
    if (!threadId) return undefined;
    const job = (async () => {
      if (chat.streamingMsgId) await chat.stop();
      await revertThreadMessages(threadId, seq, restoreGit);
      await chat.loadMessages(threadId);
      refreshSessions();
      inject(content);
    })();
    return perform(job);
  };
}
