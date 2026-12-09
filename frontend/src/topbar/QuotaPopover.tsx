import { useEffect, useRef, useState } from "react";
import type { CliQuotaView } from "../api";
import { cliLabel, formatUsd, quotaLevel } from "../shared/format";
import { IconRefresh } from "../shared/icons";
import { vi } from "../shared/vi";
import { Meter, cooldownMinutes } from "./QuotaChip";

export interface QuotaPopoverProps {
  quota: CliQuotaView;
  onClose: () => void;
  onRefreshQuota: () => Promise<void>;
}

function resetText(iso: string | null): string | null {
  if (!iso) return null;
  const raw = iso.trim();
  const d = /^\d{9,13}$/.test(raw) ? new Date(raw.length <= 10 ? Number(raw) * 1000 : Number(raw)) : new Date(raw);
  if (Number.isNaN(d.getTime())) return vi.quota.resetAt(raw);
  const p = (n: number) => String(n).padStart(2, "0");
  return vi.quota.resetAt(`${p(d.getHours())}:${p(d.getMinutes())} ${p(d.getDate())}/${p(d.getMonth() + 1)}`);
}

function Row({
  label,
  pct,
  reset,
  cooldown,
}: { label: string; pct: number | null; reset: string | null; cooldown: number | null }) {
  const level = quotaLevel(pct, cooldown);
  return (
    <div className="pop-row">
      <span>{label}</span>
      {pct === null ? (
        <b className="num" style={{ color: "var(--text-3)" }}>
          {vi.quota.unknown}
        </b>
      ) : (
        <b className={`num s-${level} q-pct`}>{`${Math.round(pct)}%`}</b>
      )}
      <Meter pct={pct} level={level} />
      {reset && <small>{reset}</small>}
    </div>
  );
}

export function QuotaPopover({ quota: q, onClose, onRefreshQuota }: QuotaPopoverProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const away = (e: MouseEvent) => {
      const t = e.target as Element;
      if (ref.current?.contains(t) || t.closest(".q-chip")) return;
      onClose();
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [onClose]);

  const mins = cooldownMinutes(q);
  const refresh = async () => {
    setBusy(true);
    try {
      await onRefreshQuota();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="popover" ref={ref} role="dialog" aria-label={`${vi.quota.title} ${cliLabel(q.cli)}`}>
      <div className="pop-head">
        <span className={`dot c-${q.cli}`} />
        <span style={{ flex: 1 }}>{cliLabel(q.cli)}</span>
        {q.plan_type && <small style={{ color: "var(--text-3)" }}>{`${vi.quota.plan}: ${q.plan_type}`}</small>}
        <button
          type="button"
          className="btn icon ghost"
          aria-label={vi.quota.refresh}
          title={vi.quota.refresh}
          disabled={busy}
          onClick={refresh}
        >
          <IconRefresh />
        </button>
      </div>
      <Row label={vi.quota.h5} pct={q.h5_used_pct} reset={resetText(q.h5_reset_at)} cooldown={q.cooldown_until} />
      <Row label={vi.quota.week} pct={q.week_used_pct} reset={resetText(q.week_reset_at)} cooldown={null} />
      {q.cli === "agy" && <Row label={vi.quota.pool3p} pct={q.agy_3p_h5_used_pct} reset={null} cooldown={null} />}
      <div className="pop-row">
        <span>{vi.quota.costDay}</span>
        <b className="num">{formatUsd(q.cost_day_usd)}</b>
      </div>
      <div className="pop-row">
        <span>{vi.quota.costWeek}</span>
        <b className="num">{formatUsd(q.cost_week_usd)}</b>
      </div>
      <div className="pop-row">
        <span>{vi.quota.cooldown}</span>
        <b className="num" style={{ color: mins > 0 ? "var(--danger)" : undefined }}>
          {mins > 0 ? vi.quota.cooldownLeft(mins) : vi.app.none}
        </b>
        {q.stale && <small>{vi.quota.stale}</small>}
      </div>
    </div>
  );
}
