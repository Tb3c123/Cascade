import { type KeyboardEvent, useState } from "react";
import type { RoomMember, TargetKind } from "../api/rooms";
import { type MentionOption, insertMention, mentionName, mentionOptions, mentionQuery, suggestMachines } from "./pingModel";

/** Bộ gõ (tiếng Việt, IME) còn đang ghép chữ: không xử lý Enter/Tab. */
export const composing = (e: KeyboardEvent) => e.nativeEvent.isComposing || e.keyCode === 229;

/** Máy được ping và gợi ý `@` của một ô nhập. */
export function usePing(members: RoomMember[], online: string[], selfId: string, body: string, setBody: (v: string) => void) {
  const [targetId, setTargetId] = useState("");
  const [targetKind, setTargetKind] = useState<TargetKind>("human");
  const [cursor, setCursor] = useState(0);
  const [caret, setCaret] = useState(0);
  const [forced, setForced] = useState(false);
  const [dismissed, setDismissed] = useState(false);
  const target = members.find((m) => m.id === targetId);
  const query = dismissed ? null : mentionQuery(body.slice(0, caret));
  const open = forced || query !== null;
  const options = open ? mentionOptions(suggestMachines(members, online, selfId, query ?? "")) : [];
  const active = Math.min(cursor, Math.max(options.length - 1, 0));
  const pick = ({ member: m, kind }: MentionOption) => {
    const at = Math.min(caret, body.length);
    const next = insertMention(body, at, mentionName(m.display_name, kind));
    setBody(next);
    setCaret(next.length - body.slice(at).replace(/^ /, "").length);
    setTargetId(m.id);
    setTargetKind(kind);
    setForced(false);
    setDismissed(true);
  };
  return {
    target, targetKind, open, options, active, pick, online, caret,
    type: (at: number) => { setCaret(at); setDismissed(false); setCursor(0); },
    move: setCaret,
    toggle: () => { setForced(!open); setDismissed(open); setCursor(0); },
    clear: () => setTargetId(""),
    reset: () => { setTargetId(""); setForced(false); },
    /** `true` nếu phím đã được danh sách gợi ý xử lý. */
    onKey: (e: KeyboardEvent) => {
      if (!open || composing(e)) return false;
      if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); setForced(false); setDismissed(true); return true; }
      if (options.length === 0 || e.shiftKey) return false;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        setCursor((active + (e.key === "ArrowDown" ? 1 : options.length - 1)) % options.length);
        return true;
      }
      if (e.key !== "Enter" && e.key !== "Tab") return false;
      e.preventDefault();
      pick(options[active]);
      return true;
    },
  };
}
