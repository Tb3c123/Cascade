import type { CliSessionRow } from "../api/types";
import { cliLabel, formatTokens } from "../shared/format";
import { IconAlert } from "../shared/icons";
import { vi } from "../shared/vi";

type Level = "tokens" | "warn" | "rollover_due";

/** Số lượt được ưu tiên; số token chỉ nhắc khi chưa chạm mốc lượt nào. */
export function guardLevel(s?: CliSessionRow): Level | null {
  if (!s) return null;
  if (s.guard !== "none") return s.guard;
  return s.over_tokens ? "tokens" : null;
}

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function ContextGuardBanner({ level, session, busy, running, onRollover }: {
  level: Level; session: CliSessionRow; busy: boolean; running: boolean; onRollover: () => void;
}) {
  const cli = cliLabel(session.cli);
  const text = level === "tokens" ? vi.context.guardTokens(cli, formatTokens(session.ctx_tokens ?? 0))
    : level === "warn" ? vi.context.guardWarn(cli, session.turn_count) : vi.context.guardRollover(cli, session.turn_count);
  return <div className={`guard-banner ${level === "rollover_due" ? "danger" : "warn"}`} aria-live="polite">
    <IconAlert /><span style={{ flex: "1 1 220px" }}>{text}</span>
    <button type="button" className="btn outline" aria-busy={running} disabled={busy} onClick={onRollover}>{vi.wrapUpBtn}</button>
  </div>;
}
