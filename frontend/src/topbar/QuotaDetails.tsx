import type { CliQuotaView } from "../api";
import { formatUsd, quotaLevel } from "../shared/format";
import { vi } from "../shared/vi";
import { formatVnReset } from "../shared/vnTime";
import { Meter, cooldownMinutes } from "./QuotaChip";

function Row({ label, pct, reset, cooldown = null }: { label: string; pct: number | null; reset: string | null; cooldown?: number | null }) {
  if (pct === null) return null;
  const level = quotaLevel(pct, cooldown);
  const at = reset ? vi.quota.resetAt(formatVnReset(reset)) : null;
  return (
    <div className="pop-row">
      <span>{label}</span>
      <b className={`num s-${level} q-pct`}>{`${Math.round(pct)}%`}</b>
      <Meter pct={pct} level={level} />
      {at && <small>{at}</small>}
    </div>
  );
}

function Value({ label, value }: { label: string; value: string | null }) {
  if (value === null) return null;
  return (
    <div className="pop-row">
      <span>{label}</span>
      <b className="num">{value}</b>
    </div>
  );
}

function Details({ q }: { q: CliQuotaView }) {
  const agy = q.cli === "agy";
  const has3p = q.agy_3p_h5_used_pct !== null || q.agy_3p_week_used_pct !== null;
  const empty = q.h5_used_pct === null && q.week_used_pct === null && !has3p;
  const usd = (n: number | null) => (n === null ? null : formatUsd(n));
  return (
    <>
      {empty && <div className="pop-row"><small>{vi.quota.empty}</small></div>}
      {agy && !empty && <div className="pop-group">{vi.quota.poolGemini}</div>}
      <Row label={vi.quota.h5} pct={q.h5_used_pct} reset={q.h5_reset_at} cooldown={q.cooldown_until} />
      <Row label={vi.quota.week} pct={q.week_used_pct} reset={q.week_reset_at} />
      {agy && has3p && (
        <>
          <div className="pop-group">{vi.quota.pool3p}</div>
          <Row label={vi.quota.h5} pct={q.agy_3p_h5_used_pct} reset={q.agy_3p_h5_reset_at} />
          <Row label={vi.quota.week} pct={q.agy_3p_week_used_pct} reset={q.agy_3p_week_reset_at} />
        </>
      )}
      <Value label={vi.quota.costDay} value={usd(q.cost_day_usd)} />
      <Value label={vi.quota.costWeek} value={usd(q.cost_week_usd)} />
      {q.cli === "claude" && <Value label={vi.quota.tokens5h} value={q.tokens_5h?.toLocaleString("vi-VN") ?? null} />}
    </>
  );
}

/** Hạn mức, chi phí, thời gian chờ của một CLI (dùng trong thẻ của hộp Quản lý CLI). */
export function QuotaDetails({ quota: q }: { quota: CliQuotaView }) {
  const mins = cooldownMinutes(q);
  return (
    <div className="cb-quota">
      <Details q={q} />
      {mins > 0 && (
        <div className="pop-row">
          <span>{vi.quota.cooldown}</span>
          <b className="num" style={{ color: "var(--danger)" }}>{vi.quota.cooldownLeft(mins)}</b>
        </div>
      )}
      {q.stale && <div className="pop-row"><small>{vi.quota.stale}</small></div>}
    </div>
  );
}
