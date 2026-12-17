import type { MessageRow, QuestionPrompt } from "../../api/types";
import { hasQuestion } from "./AiBody";

/** Gom "AI hỏi → người dùng trả lời → AI (cùng CLI)" thành một nhóm; tin khác đứng riêng. */
export function groupMessages(messages: MessageRow[], live?: Record<string, QuestionPrompt>): MessageRow[][] {
  const groups: MessageRow[][] = [];
  let i = 0;
  while (i < messages.length) {
    const first = messages[i++];
    const group = [first];
    let last = first;
    while (last.role === "assistant" && hasQuestion(last, live?.[last.id]) && messages[i]?.role === "user") {
      group.push(messages[i++]);
      const next = messages[i];
      if (next?.role !== "assistant" || (next.cli ?? "agy") !== (first.cli ?? "agy")) break;
      group.push(next);
      last = next;
      i++;
    }
    groups.push(group);
  }
  return groups;
}

/** CLI trả lời tin người dùng này; chưa có thì lấy CLI của tin AI gần nhất trước đó. */
export function replyCli(messages: MessageRow[], index: number): MessageRow["cli"] {
  const after = messages.slice(index + 1).find((m) => m.role === "assistant");
  if (after?.cli) return after.cli;
  return (
    messages
      .slice(0, index)
      .reverse()
      .find((m) => m.role === "assistant" && m.cli)?.cli ?? null
  );
}
