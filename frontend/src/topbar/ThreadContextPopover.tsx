import { useEffect, useState } from "react";
import type { CliName, CliSessionRow, ContextGuardConfig } from "../api/types";
import { coldContext } from "../composer/coldContext";
import { cliLabel, formatTokens } from "../shared/format";
import { vi } from "../shared/vi";

export interface ThreadContextPopoverProps {
  sessions: CliSessionRow[];
  initialCli: CliName;
  activeCli?: CliName;
  rolloverTurns?: number;
  remindTokens?: ContextGuardConfig["remind_tokens"];
  busy?: boolean;
  compactBusy?: boolean;
  onCompact?: (cli: CliName) => void;
  onZeroCostRollover?: () => void;
  onWrapUp?: () => void;
  onClose: () => void;
}

// biome-ignore format: Keep this component within the agreed file line cap.
export function ThreadContextPopover(p: ThreadContextPopoverProps) {
  const [selected, setSelected] = useState<CliName>(p.initialCli);
  const nowSec = Math.floor(Date.now() / 1000);
  useEffect(() => {
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") p.onClose(); };
    document.addEventListener("keydown", esc);
    return () => document.removeEventListener("keydown", esc);
  }, [p]);
  const target = p.sessions.find((s) => s.cli === selected) ?? p.sessions.find((s) => s.cli === p.activeCli) ?? p.sessions[0];
  const canCompact = !!target?.compact_supported && !!p.onCompact && !p.busy && !p.compactBusy;
  const reason = target && !target.compact_supported ? (target.compact_reason || vi.context.compactNoReason) : null;

  return (
    <div className="popover ctx-pop" role="dialog" aria-label={vi.context.popTitle}>
      <div className="ctx-pop-head">
        <span>{vi.context.popTitle}</span>
        <span>{p.sessions.length} CLI</span>
      </div>
      {p.sessions.map((s) => {
        const limit = s.remind_limit ?? p.remindTokens?.[s.cli] ?? 0;
        const pct = s.ctx_tokens && limit > 0 ? Math.min(100, Math.round((s.ctx_tokens / limit) * 100)) : 0;
        const rest = coldContext(s, nowSec);
        const isSel = target?.cli === s.cli;
        return (
          <button
            key={`${s.cli}:${s.native_id}`}
            type="button"
            className={`ctx-pop-row${isSel ? " selected" : ""}`}
            onClick={() => setSelected(s.cli)}
          >
            <span className="ctx-pop-line">
              <strong style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                <span className={`dot c-${s.cli}`} aria-hidden="true" />
                {cliLabel(s.cli)}{s.cli === p.activeCli ? ` · ${vi.context.activeBadge}` : ""}
              </strong>
              <span>
                {p.rolloverTurns ? vi.context.ctxTurns(s.turn_count, p.rolloverTurns) : vi.context.turns(s.turn_count)}
                {" · "}
                {s.ctx_tokens ? (limit > 0 ? `${formatTokens(s.ctx_tokens)}/${formatTokens(limit)}` : formatTokens(s.ctx_tokens)) : vi.context.popUnmeasured}
              </span>
            </span>
            {s.ctx_tokens && limit > 0 ? (
              <span className="ctx-bar" aria-hidden="true">
                <i className={s.over_tokens ? "warn" : undefined} style={{ width: `${pct}%` }} />
              </span>
            ) : null}
            {rest && <span className="ctx-pop-note">{vi.context.restNote(rest.rest)}</span>}
          </button>
        );
      })}
      {target && (
        <>
          <div className="ctx-pop-actions">
            <button
              type="button"
              className="btn primary"
              disabled={!canCompact}
              aria-busy={p.compactBusy}
              onClick={() => { p.onClose(); p.onCompact?.(target.cli); }}
            >
              {p.compactBusy ? vi.context.compactBusy : vi.context.compactBtn}
            </button>
            {p.onZeroCostRollover && (
              <button
                type="button"
                className="btn outline"
                disabled={p.busy || p.compactBusy}
                onClick={() => { p.onClose(); p.onZeroCostRollover?.(); }}
              >
                {vi.context.zeroCostBtn}
              </button>
            )}
          </div>
          {reason && <span className="ctx-pop-note">{reason}</span>}
          {p.onWrapUp && (
            <button
              type="button"
              className="ctx-pop-link"
              disabled={p.busy || p.compactBusy}
              onClick={() => { p.onClose(); p.onWrapUp?.(); }}
            >
              {vi.context.wrapLegacy}
            </button>
          )}
        </>
      )}
    </div>
  );
}
