import type { MessageRow, SendMessageResp } from "../api/types";

type Base = Pick<MessageRow, "thread_id" | "run_id" | "cli" | "status" | "created_at">;

/** Tin được xếp hàng chờ worktree: giữ tin người dùng, bỏ ô trả lời tạm. */
export const keepQueued = (messages: MessageRow[], temp: string) =>
  messages.filter((m) => m.id !== temp).map((m) => (m.id === `${temp}-user` ? { ...m, status: "done" } : m));

/** Máy chủ đã nhận lượt: thay id tạm của câu trả lời và đặt `seq` thật cho cả cặp (Hoàn tác dựa vào `seq`). */
export const startTurn = (messages: MessageRow[], temp: string, result: SendMessageResp) =>
  messages.map((m) => {
    if (m.id === temp) return { ...m, id: result.message_id, seq: result.assistant_seq, run_id: result.run_id, cli: result.cli, status: "running" };
    return m.id === `${temp}-user` ? { ...m, seq: result.user_seq, run_id: result.run_id, status: "done" } : m;
  });

/** Cặp tin nhắn tạm (người dùng + trợ lý) hiện ngay khi gửi. `lastSeq` là `seq` lớn nhất đang có. `attachments` chỉ giữ ở client. */
export function optimisticTurn(base: Base, temp: string, lastSeq: number, content: string, attachments?: MessageRow["attachments"]): MessageRow[] {
  return [
    { ...base, id: `${temp}-user`, seq: lastSeq + 1, role: "user", content, ...(attachments?.length ? { attachments } : {}) },
    { ...base, id: temp, seq: lastSeq + 2, role: "assistant", content: "" },
  ];
}
