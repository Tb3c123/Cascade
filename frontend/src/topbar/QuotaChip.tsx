import { authVi } from "../cliauth/text";
import type { CliQuotaView } from "../api";
import { cliLabel, quotaLevel } from "../shared/format";
import { IconClock } from "../shared/icons";
import { vi } from "../shared/vi";
import { updatesVi } from "../updates/text";

/** Cửa sổ căng nhất (5 giờ hoặc tuần) để chip không báo thấp hơn thực tế. */
export function tightestWindow(q: CliQuotaView): { pct: number | null; label: string } {
  const { h5_used_pct: h5, week_used_pct: wk } = q;
  if (wk !== null && (h5 === null || wk > h5)) return { pct: wk, label: vi.quota.winWeek };
  return { pct: h5, label: h5 === null ? "" : vi.quota.win5h };
}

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
  hasUpdate?: boolean;
  loggedOut?: boolean;
  onToggle: () => void;
}

export function QuotaChip({ quota: q, expanded, hasUpdate = false, loggedOut = false, onToggle }: QuotaChipProps) {
  const { pct, label } = tightestWindow(q);
  const level = quotaLevel(pct, q.cooldown_until);
  const mins = cooldownMinutes(q);
  return (
    <button
      type="button"
      className={`q-chip s-${level}`}
      aria-expanded={expanded}
      aria-haspopup="dialog"
      onClick={onToggle}
    >
      {loggedOut && <span className="q-alert" title={authVi.off} />}
      <span className={`dot c-${q.cli}`} />
      <span className="q-name">{cliLabel(q.cli)}</span>
      {hasUpdate && <span className="q-new" title={updatesVi.update} />}
      <Meter pct={mins > 0 ? 100 : pct} level={level} />
      {mins > 0 ? (
        <span className="q-pct num" style={{ display: "inline-flex", alignItems: "center", gap: 3 }}>
          <IconClock />
          {mins}m
        </span>
      ) : (
        <>
          <span className="q-pct num">{pct === null ? "—" : `${Math.round(pct)}%`}</span>
          {label && <small className="q-win">{label}</small>}
        </>
      )}
    </button>
  );
}
