import { IconAlert } from "../shared/icons";
import { vi } from "../shared/vi";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function ContextGuardBanner({ level, busy, running, onRollover }: {
  level: "warn" | "rollover_due"; busy: boolean; running: boolean; onRollover: () => void;
}) {
  return <div className={`guard-banner ${level === "warn" ? "warn" : "danger"}`} aria-live="polite">
    <IconAlert /><span>{level === "warn" ? vi.context.guardWarn : vi.context.guardRollover}</span>
    <button type="button" className="btn outline" aria-busy={running} disabled={busy} onClick={onRollover}>{level === "warn" ? vi.context.rollover : vi.wrapUpBtn}</button>
  </div>;
}
