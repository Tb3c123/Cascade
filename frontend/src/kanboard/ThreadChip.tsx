import type { LinkedKanboardThread } from "../api/types";
import { cliLabel } from "../shared/format";
import { kb } from "./text";

/** Nhãn CLI + trạng thái của một hội thoại gắn thẻ. */
export function ThreadChip({ thread }: { thread: LinkedKanboardThread }) {
  const cli = thread.preferred_cli;
  return (
    <span className={`kbv-chip c-${cli}${thread.has_active_run ? " running" : ""}`}>
      <span className="dot" aria-hidden="true" />
      <span>{cli === "agy" || cli === "claude" || cli === "codex" ? cliLabel(cli) : "Auto"}</span>
      {thread.has_active_run && <span>· {kb.running}</span>}
      <span className="kbv-chip-title">{thread.title}</span>
    </span>
  );
}
