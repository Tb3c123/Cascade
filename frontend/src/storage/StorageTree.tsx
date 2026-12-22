import { useState } from "react";
import type { Conversation } from "../api/storage";
import { cliLabel, formatTokens } from "../shared/format";
import { vi } from "../shared/vi";
import { Preview } from "./Preview";
import { formatBytes, groupBy, isOrphan, keyOf, selectable, totals } from "./tree";

export interface StorageTreeProps {
  items: Conversation[];
  selected: Set<string>;
  unlocked: Set<string>;
  onSelect: (keys: string[], on: boolean) => void;
  onUnlock: (key: string) => void;
}

function Summary({ name, items, p, cli }: { name: string; items: Conversation[]; p: StorageTreeProps; cli?: string }) {
  const t = totals(items);
  const keys = items.filter((c) => selectable(c, p.unlocked)).map(keyOf);
  const all = keys.length > 0 && keys.every((k) => p.selected.has(k));
  return (
    <summary className="st-summary">
      <input type="checkbox" aria-label={name} checked={all} disabled={!keys.length}
        onClick={(e) => e.stopPropagation()} onChange={() => p.onSelect(keys, !all)} />
      {cli && <span className={`dot c-${cli}`} />}
      <b>{name}</b>
      <span className="st-meta st-summary-meta">
        {vi.storage.count(items.length)} · <code>{formatBytes(t.bytes)}</code>
        {t.tokens !== null && ` · ${vi.storage.tokens(formatTokens(t.tokens))}`}
      </span>
    </summary>
  );
}

function Row({ c, p }: { c: Conversation; p: StorageTreeProps }) {
  const key = keyOf(c);
  const s = vi.storage;
  const [open, setOpen] = useState(false);
  const lock = c.lock && { running: s.running, recent: s.recent, pinned: s.pinned, unknown: s.unknown }[c.lock];
  return (
    <li className="st-row">
      <input type="checkbox" aria-label={c.title} checked={p.selected.has(key)} disabled={!selectable(c, p.unlocked)}
        onChange={(e) => p.onSelect([key], e.target.checked)} />
      <div className="st-row-head">
        <span className="st-title" title={c.native_id}>{c.title}</span>
        <span className="st-size">{formatBytes(c.bytes)}</span>
      </div>
      <span className="st-meta">
        {c.context_tokens !== null && `${s.context(formatTokens(c.context_tokens))} · `}
        {c.tokens === null ? s.noTokens : s.tokens(formatTokens(c.tokens))}
        {" · "}{new Date(c.modified_at * 1000).toLocaleDateString("vi-VN")}
        {" · "}<code>{c.native_id.slice(0, 8)}</code>
      </span>
      <span className="st-tags">
        <button type="button" className="ctl" aria-expanded={open} onClick={() => setOpen(!open)}>{open ? s.hide : s.view}</button>
        {c.thread_title && <span className="ds-pill is-ok">{s.linked(c.thread_title)}</span>}
        {isOrphan(c) && <span className="ds-pill is-warn" title={s.orphanTip}>{s.orphanBadge}</span>}
        {!c.from_cascade && !c.thread_id && <span className="ds-pill">{s.external}</span>}
        {lock && <span className="ds-pill is-warn">{lock}</span>}
        {c.lock === "pinned" && !p.unlocked.has(key) && (
          <button type="button" className="ctl" onClick={() => p.onUnlock(key)}>{s.unlock}</button>
        )}
      </span>
      {open && <Preview cli={c.cli} nativeId={c.native_id} />}
    </li>
  );
}

export function StorageTree(p: StorageTreeProps) {
  return (
    <div className="st-tree">
      {groupBy(p.items, (c) => c.cli).map(([cli, ofCli]) => (
        <details key={cli} open className="ds-card st-cli">
          <Summary name={cliLabel(ofCli[0].cli)} items={ofCli} p={p} cli={cli} />
          {groupBy(ofCli, (c) => c.project ?? vi.storage.free).map(([project, rows]) => (
            <details key={project} className="st-project">
              <Summary name={project} items={rows} p={p} />
              <ul>{rows.map((c) => <Row key={keyOf(c)} c={c} p={p} />)}</ul>
            </details>
          ))}
        </details>
      ))}
    </div>
  );
}
