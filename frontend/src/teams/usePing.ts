import { type KeyboardEvent, useState } from "react";
import type { RoomMember } from "../api/rooms";
import { insertMention, mentionQuery, suggestMachines } from "./pingModel";

/** Máy được ping và gợi ý `@` của một ô nhập. */
export function usePing(members: RoomMember[], online: string[], selfId: string, body: string, setBody: (v: string) => void) {
  const [targetId, setTargetId] = useState("");
  const [caret, setCaret] = useState(0);
  const [forced, setForced] = useState(false);
  const [dismissed, setDismissed] = useState(false);
  const target = members.find((m) => m.id === targetId);
  const query = dismissed ? null : mentionQuery(body.slice(0, caret));
  const open = forced || query !== null;
  const options = open ? suggestMachines(members, online, selfId, query ?? "") : [];
  const pick = (m: RoomMember) => {
    const at = Math.min(caret, body.length);
    const next = insertMention(body, at, m.display_name);
    setBody(next);
    setCaret(next.length - body.slice(at).replace(/^ /, "").length);
    setTargetId(m.id);
    setForced(false);
    setDismissed(true);
  };
  return {
    target, open, options, pick, online,
    type: (at: number) => { setCaret(at); setDismissed(false); },
    move: setCaret,
    toggle: () => { setForced(!open); setDismissed(open); },
    clear: () => setTargetId(""),
    reset: () => { setTargetId(""); setForced(false); },
    /** `true` nếu phím đã được danh sách gợi ý xử lý. */
    onKey: (e: KeyboardEvent) => {
      if (!open || e.nativeEvent.isComposing) return false;
      if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); setForced(false); setDismissed(true); return true; }
      if (options.length === 0 || e.shiftKey || (e.key !== "Enter" && e.key !== "Tab")) return false;
      e.preventDefault();
      pick(options[0]);
      return true;
    },
  };
}
