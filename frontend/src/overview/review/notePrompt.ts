import { reviewVi as t } from "./text";
import type { ReviewNote } from "./useReviewNotes";

/** Gộp ghi chú thành một tin gắn tệp và dòng, để agent sửa hết trong một lượt. */
export function buildNotesPrompt(notes: ReviewNote[], scope: string): string {
  const items = notes.map((n, i) => {
    const code = n.code.length > 1200 ? `${n.code.slice(0, 1200)}\n…` : n.code;
    return `${i + 1}. \`${n.path}\` ${n.label}\n~~~\n${code}\n~~~\n→ ${n.body.trim()}`;
  });
  return `${t.promptHead(t.scopes[scope] ?? scope)}\n\n${items.join("\n\n")}`;
}
