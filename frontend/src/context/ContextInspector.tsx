import type { CliName } from "../api/types";
import { CliCard } from "./CliCard";
import { orderClis } from "./model";
import { ctxText } from "./text";
import type { useContextDetail } from "./useContextDetail";

export interface ContextInspectorProps {
  id: string;
  ctx: ReturnType<typeof useContextDetail>;
  threadId: string | null;
  activeCli: CliName;
  busy?: boolean;
  compactBusy?: boolean;
  onUse: (cli: CliName) => void;
  onCompact?: (cli: CliName) => void;
  onSettingsChanged?: () => void;
  onClose: () => void;
}

export function ContextInspector(p: ContextInspectorProps) {
  const { ctx } = p;
  return (
    <div className="popover ctxi-pop" id={p.id} role="dialog" aria-label={ctxText.title}>
      <div className="ctxi-top">
        <strong>{ctxText.title}</strong>
        <button type="button" className="btn icon ghost" aria-label={ctxText.refresh} title={ctxText.refresh}
          disabled={!p.threadId || ctx.loading || ctx.measuring} onClick={ctx.refresh}>↻</button>
        <button type="button" className="btn icon ghost" aria-label={ctxText.close} onClick={p.onClose}>✕</button>
      </div>
      <div className="ctxi-body">
        {!p.threadId && <p className="ctxi-muted">{ctxText.noThread}</p>}
        {ctx.error && <p className="ctxi-error" role="alert">{ctx.error}</p>}
        {!ctx.data && ctx.loading && <p className="ctxi-muted" aria-live="polite">{ctxText.loading}</p>}
        {ctx.data && orderClis(ctx.data.clis).map((d) => (
          <CliCard key={d.cli} d={d} active={d.cli === p.activeCli} measuring={ctx.measuring && d.cli === "claude"}
            busy={p.busy} compactBusy={p.compactBusy} onUse={p.onUse}
            onCompact={p.onCompact}
            onThreshold={(cli, n) => void ctx.setThreshold(cli, n).then((ok) => { if (ok) p.onSettingsChanged?.(); })} />
        ))}
      </div>
    </div>
  );
}
