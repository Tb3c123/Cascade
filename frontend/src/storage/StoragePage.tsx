import { useCallback, useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import type { CliName } from "../api";
import { type Conversation, type DeleteOutcome, deleteConversations, getInventory } from "../api/storage";
import { useBusy } from "../shared/busy/useBusy";
import { cliLabel } from "../shared/format";
import { IconRefresh, IconX } from "../shared/icons";
import { vi } from "../shared/vi";
import { StorageTree } from "./StorageTree";
import { type Filter, formatBytes, groupBy, keyOf, type Sort, totals, visible } from "./tree";
import "./storage.css";

export function StoragePage({ onClose }: { onClose: () => void }) {
  const [items, setItems] = useState<Conversation[] | null>(null);
  const [filter, setFilter] = useState<Filter>("all");
  const [cliFilter, setCliFilter] = useState<CliName | null>(null);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<Sort>("size");
  const [selected, setSelected] = useState(new Set<string>());
  const [unlocked, setUnlocked] = useState(new Set<string>());
  const [preview, setPreview] = useState<DeleteOutcome[] | null>(null);
  const [notice, setNotice] = useState("");
  const [busy, run] = useBusy();
  const s = vi.storage;

  const load = useCallback(() => {
    setItems(null);
    setSelected(new Set());
    return getInventory().then((r) => setItems(r.items), () => { setItems([]); setNotice(vi.storage.failed); });
  }, []);
  useEffect(() => { void load(); }, [load]);

  const allStats = useMemo(() => totals(items ?? []), [items]);
  const cliGroups = useMemo(() => groupBy(items ?? [], (c) => c.cli), [items]);
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return visible(items ?? [], filter, sort).filter((c) => (!cliFilter || c.cli === cliFilter) && (!q || `${c.title} ${c.native_id} ${c.project ?? ""}`.toLowerCase().includes(q)));
  }, [items, filter, sort, cliFilter, query]);

  const targets = (items ?? []).filter((c) => selected.has(keyOf(c)));
  const submit = async (dryRun: boolean) => {
    try {
      const unlock = targets.filter((c) => unlocked.has(keyOf(c))).map((c) => c.native_id);
      const { results } = await deleteConversations(targets.map(({ cli, native_id }) => ({ cli, native_id })), unlock, dryRun);
      if (dryRun) { setPreview(results); return; }
      const ok = results.filter((r) => r.ok);
      const failed = results.filter((r) => !r.ok).map((r) => `${cliLabel(r.cli)} ${r.native_id.slice(0, 8)}: ${r.error}`);
      setNotice([s.done(ok.length, formatBytes(ok.reduce((n, r) => n + r.bytes, 0))), ...(failed.length ? [s.skipped, ...failed] : [])].join("\n"));
      setPreview(null);
      await load();
    } catch { setNotice(s.failed); setPreview(null); }
  };

  const select = (keys: string[], on: boolean) => {
    setPreview(null);
    setSelected((prev) => { const next = new Set(prev); for (const k of keys) on ? next.add(k) : next.delete(k); return next; });
  };

  const ready = preview?.filter((r) => r.ok) ?? [];
  return createPortal(
    <div className="st-page" role="dialog" aria-modal="true" aria-label={s.title}>
      <div className="ds-wrap">
        <header className="st-head">
          <div className="ds-title">
            <h2>{s.title}</h2>
            {items && <span className="ds-pill">{formatBytes(allStats.bytes)} · {s.count(items.length)}</span>}
          </div>
          <button type="button" className="btn icon ghost" aria-label={vi.quota.refresh} aria-busy={busy === "load"} disabled={!!busy} onClick={() => void run("load", load)}><IconRefresh /></button>
          <button type="button" className="btn icon ghost" aria-label={vi.app.close} onClick={onClose}><IconX /></button>
        </header>

        {items && (
          <div className="st-top">
            <div className="ds-card st-bar-card">
              <div className="ds-card-head">
                <h3>Tỷ trọng dung lượng</h3>
                <span className="st-meta">{formatBytes(allStats.bytes)} tổng cộng · {s.orphans(allStats.orphans)}</span>
              </div>
              <div className="st-bar" role="img" aria-label="Phân bổ dung lượng theo CLI">
                {cliGroups.map(([cli, rows]) => {
                  const pct = allStats.bytes > 0 ? (totals(rows).bytes / allStats.bytes) * 100 : 0;
                  return pct > 0 ? <span key={cli} className={`st-seg c-${cli}`} style={{ width: `${pct}%` }} title={`${cliLabel(rows[0].cli)}: ${pct.toFixed(1)}%`} /> : null;
                })}
              </div>
            </div>
            <div className="st-cards">
              {cliGroups.map(([cli, rows]) => {
                const t = totals(rows);
                const pct = allStats.bytes > 0 ? Math.round((t.bytes / allStats.bytes) * 100) : 0;
                const active = cliFilter === cli;
                return (
                  <button key={cli} type="button" className={`ds-kpi st-cli-card${active ? " is-active" : ""}`} aria-pressed={active} onClick={() => setCliFilter(active ? null : rows[0].cli)}>
                    <span><span className={`dot c-${cli}`} /> {cliLabel(rows[0].cli)}</span>
                    <b>{formatBytes(t.bytes)}</b>
                    <small>{pct}% · {s.count(rows.length)} · {s.orphans(t.orphans)}</small>
                  </button>
                );
              })}
            </div>
          </div>
        )}

        <div className="st-tools">
          <div className="st-filters">
            {(["all", "orphan", "old"] as const).map((f) => (
              <button key={f} type="button" className="ctl" aria-pressed={filter === f} onClick={() => setFilter(f)}>{s[f]}</button>
            ))}
            {cliFilter && <button type="button" className="ctl" onClick={() => setCliFilter(null)}>Bỏ lọc {cliLabel(cliFilter)} ×</button>}
          </div>
          <input className="st-search" type="search" value={query} placeholder="Tìm tên, ID hoặc dự án…" aria-label="Tìm hội thoại" onChange={(e) => setQuery(e.target.value)} />
          <button type="button" className="ctl" onClick={() => setSort(sort === "size" ? "age" : "size")}>{sort === "size" ? s.bySize : s.byAge}</button>
        </div>

        {notice && <p className="st-notice ds-banner" role="status">{notice}</p>}
        {items === null ? <p className="empty">{s.loading}</p> : (
          shown.length === 0 ? <p className="empty">{s.empty}</p> : (
            <StorageTree items={shown} selected={selected} unlocked={unlocked}
              onSelect={select} onUnlock={(k) => setUnlocked((u) => new Set(u).add(k))} />
          )
        )}

        {targets.length > 0 && (
          <footer className="st-foot">
            {preview === null ? (
              <>
                <span>{s.selected(targets.length, formatBytes(totals(targets).bytes))}</span>
                <button type="button" className="ctl" onClick={() => setSelected(new Set())}>Bỏ chọn</button>
                <button type="button" className="btn primary" aria-busy={busy === "review"} disabled={!!busy} onClick={() => void run("review", () => submit(true))}>{s.review}</button>
              </>
            ) : (
              <>
                <span>
                  <b>{s.confirmTitle(ready.length, formatBytes(ready.reduce((n, r) => n + r.bytes, 0)))}</b>
                  <small>{s.confirmNote}</small>
                  <span className="st-names">{ready.map((r) => <small key={`${r.cli}:${r.native_id}`}>{cliLabel(r.cli)} · {targets.find((c) => c.native_id === r.native_id)?.title}</small>)}</span>
                  {preview.filter((r) => !r.ok).map((r) => <small key={r.native_id}>{r.native_id.slice(0, 8)}: {r.error}</small>)}
                </span>
                <button type="button" className="ctl" onClick={() => setPreview(null)}>{vi.app.cancel}</button>
                <button type="button" className="btn primary st-danger" aria-busy={busy === "confirm"} disabled={!!busy || !ready.length} onClick={() => void run("confirm", () => submit(false))}>{s.confirm}</button>
              </>
            )}
          </footer>
        )}
      </div>
    </div>,
    document.body,
  );
}
