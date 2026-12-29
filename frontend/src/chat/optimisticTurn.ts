import type { MessageRow } from "../api/types";

type Base = Pick<MessageRow, "thread_id" | "run_id" | "cli" | "status" | "created_at">;

/** Tin được xếp hàng chờ worktree: giữ tin người dùng, bỏ ô trả lời tạm. */
export const keepQueued = (messages: MessageRow[], temp: string) =>
  messages.filter((m) => m.id !== temp).map((m) => (m.id === `${temp}-user` ? { ...m, status: "done" } : m));

/** Cặp tin nhắn tạm (người dùng + trợ lý) hiện ngay khi gửi. `attachments` chỉ giữ ở client. */
export function optimisticTurn(base: Base, temp: string, seq: number, content: string, attachments?: MessageRow["attachments"]): MessageRow[] {
  return [
    { ...base, id: `${temp}-user`, seq: seq + 1, role: "user", content, ...(attachments?.length ? { attachments } : {}) },
    { ...base, id: temp, seq: seq + 2, role: "assistant", content: "" },
  ];
}
