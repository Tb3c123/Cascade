import { useState } from "react";
import type { CliName } from "../api/types";
import { CliDetail } from "./CliDetail";
import { ThresholdSelect } from "./ThresholdSelect";
import { UsageBar } from "./UsageBar";
import { CLI_TITLE, ctxLevel, shortTokens, summaryOf, usedPct } from "./model";
import { ctxText } from "./text";
import type { ContextCliDetail } from "./types";

export interface CliCardProps {
  d: ContextCliDetail;
  active: boolean;
  measuring: boolean;
  busy?: boolean;
  compactBusy?: boolean;
  onUse: (cli: CliName) => void;
  onCompact?: (cli: CliName) => void;
  onThreshold: (cli: CliName, tokens: number) => void;
}

export function CliCard({ d, active, measuring, ...p }: CliCardProps) {
  const [open, setOpen] = useState(false);
  const pct = usedPct(d.used, d.window);
  const canCompact = d.has_session && !!p.onCompact && !p.busy && !p.compactBusy && d.state === "idle";
  const status = measuring || d.state === "measuring" ? ctxText.measuring : d.state === "running" ? ctxText.running : null;
  return (
    <section className={`ctxi-card c-${d.cli}${active ? " active" : ""}`} aria-label={CLI_TITLE[d.cli]}>
      <div className="ctxi-head">
        <span className="ctxi-name"><span className="dot" aria-hidden="true" />{CLI_TITLE[d.cli]}{d.model ? ` · ${d.model}` : ""}</span>
        {active && <span className="ctxi-badge">{ctxText.active}</span>}
        {!d.has_session && <span className="ctxi-badge off">{ctxText.noSession}</span>}
        <span className={`ctxi-num ${ctxLevel(d)}`}>
          {d.used === null ? `${ctxText.unmeasured} / ${shortTokens(d.window)}` : `${pct}% · ${shortTokens(d.used)} / ${shortTokens(d.window)}`}
        </span>
      </div>
      <UsageBar used={d.used} window={d.window} breakdown={d.breakdown} pct={pct} />
      <div className="ctxi-summary">{summaryOf(d)}</div>
      {status && <div className="ctxi-muted" aria-live="polite">{status}</div>}
      <div className="ctxi-actions">
        <ThresholdSelect cli={d.cli} value={d.rotate.setting} limit={d.rotate.limit} onChange={(n) => p.onThreshold(d.cli, n)} />
        <span className="ctxi-spacer" />
        {!active && <button type="button" className="btn" title={ctxText.use(CLI_TITLE[d.cli])} onClick={() => p.onUse(d.cli)}>{ctxText.useShort}</button>}
        {d.cli === "claude" && d.compact_supported && (
          <button type="button" className="btn primary" disabled={!canCompact} aria-busy={p.compactBusy} onClick={() => p.onCompact?.(d.cli)}>
            {p.compactBusy ? ctxText.compacting : ctxText.compact}
          </button>
        )}
        <button type="button" className="btn" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
          {open ? `${ctxText.collapse} ⌃` : `${ctxText.detail} ⌄`}
        </button>
      </div>
      {d.cli === "claude" && !d.compact_supported && d.compact_reason && <div className="ctxi-muted">{d.compact_reason}</div>}
      {open && <CliDetail d={d} />}
    </section>
  );
}
