import { type KeyboardEvent, useState } from "react";
import type { TeamAgent } from "../../api/roomIssues";
import { addMention, insertMention, mentionQuery, suggestAgents } from "./mention";

/** Trạng thái gợi ý `@mention` của một ô nhập. */
export function useMention(agents: TeamAgent[], body: string, setBody: (v: string) => void) {
  const [picked, setPicked] = useState<string[]>([]);
  const [caret, setCaret] = useState(0);
  const [forced, setForced] = useState(false);
  const [dismissed, setDismissed] = useState(false);
  const chosen = picked.flatMap((id) => agents.find((a) => a.id === id) ?? []);
  const ids = chosen.map((a) => a.id);
  const query = dismissed ? null : mentionQuery(body.slice(0, caret));
  const open = forced || query !== null;
  const options = open ? suggestAgents(agents, query ?? "", ids) : [];
  const close = () => { setForced(false); setDismissed(true); };
  const pick = (a: TeamAgent) => {
    const at = Math.min(caret, body.length);
    const next = insertMention(body, at, a.name);
    setBody(next);
    setCaret(next.length - body.slice(at).replace(/^ /, "").length);
    setPicked(addMention(ids, a.id));
    setForced(false);
  };
  return {
    chosen, ids, open, options, pick,
    type: (at: number) => { setCaret(at); setDismissed(false); },
    move: setCaret,
    toggle: () => { setForced(!open); setDismissed(open); },
    remove: (id: string) => setPicked(ids.filter((x) => x !== id)),
    reset: () => { setPicked([]); setForced(false); },
    /** `true` nếu phím đã được danh sách gợi ý xử lý. */
    onKey: (e: KeyboardEvent) => {
      if (!open || e.nativeEvent.isComposing) return false;
      if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); return true; }
      if (options.length === 0 || e.shiftKey || (e.key !== "Enter" && e.key !== "Tab")) return false;
      e.preventDefault();
      pick(options[0]);
      return true;
    },
  };
}
