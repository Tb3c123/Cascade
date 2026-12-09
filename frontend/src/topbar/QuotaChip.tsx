import type { CliQuotaView } from "../api";
import { cliLabel, quotaLevel } from "../shared/format";
import { IconClock } from "../shared/icons";

export function cooldownMinutes(q: CliQuotaView): number {
  if (!q.cooldown_until) return 0;
  return Math.max(0, Math.ceil((q.cooldown_until - Date.now() / 1000) / 60));
}

export function Meter({ pct, level }: { pct: number | null; level: string }) {
  return (
    <div className={`meter s-${level}`}>
      <i style={{ width: `${Math.min(100, Math.max(0, pct ?? 0))}%` }} />
    </div>
  );
}

export interface QuotaChipProps {
  quota: CliQuotaView;
  expanded: boolean;
  onToggle: () => void;
}

export function QuotaChip({ quota: q, expanded, onToggle }: QuotaChipProps) {
  const level = quotaLevel(q.h5_used_pct, q.cooldown_until);
  const mins = cooldownMinutes(q);
  return (
    <button
      type="button"
      className={`q-chip s-${level}`}
      aria-expanded={expanded}
      aria-haspopup="dialog"
      onClick={onToggle}
    >
      <span className={`dot c-${q.cli}`} />
      <span className="q-name">{cliLabel(q.cli)}</span>
      <Meter pct={mins > 0 ? 100 : q.h5_used_pct} level={level} />
      {mins > 0 ? (
        <span className="q-pct num" style={{ display: "inline-flex", alignItems: "center", gap: 3 }}>
          <IconClock />
          {mins}m
        </span>
      ) : (
        <span className="q-pct num">{q.h5_used_pct === null ? "—" : `${Math.round(q.h5_used_pct)}%`}</span>
      )}
    </button>
  );
}
