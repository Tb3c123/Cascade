// @mention trong bình luận: tìm từ khóa sau `@`, gợi ý và chọn tối đa 2 Agent.
import type { TeamAgent } from "../../api/roomIssues";

export const MAX_MENTIONS = 2;

/** Từ khóa đang gõ sau `@` ở cuối đoạn trước con trỏ; `null` nếu không phải đang mention. */
export const mentionQuery = (before: string): string | null => /(?:^|\s)@([^@\s]*)$/.exec(before)?.[1] ?? null;

export function suggestAgents(agents: TeamAgent[], query: string, picked: string[]): TeamAgent[] {
  if (picked.length >= MAX_MENTIONS) return [];
  const needle = query.toLowerCase();
  return agents.filter((a) => a.enabled && !picked.includes(a.id) && `${a.name} ${a.role}`.toLowerCase().includes(needle));
}

export const addMention = (picked: string[], id: string) =>
  picked.includes(id) || picked.length >= MAX_MENTIONS ? picked : [...picked, id];

/** Thay `@từ-khóa` đang gõ (hoặc chèn mới tại con trỏ) bằng `@Tên `. */
export function insertMention(text: string, caret: number, name: string): string {
  const before = text.slice(0, caret);
  const query = mentionQuery(before);
  const head = query === null ? before.replace(/(\S)$/, "$1 ") : before.slice(0, before.length - query.length - 1);
  return `${head}@${name} ${text.slice(caret).replace(/^ /, "")}`;
}
