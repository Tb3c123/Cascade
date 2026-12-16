import { useCallback, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { type Conversation, type DeleteOutcome, deleteConversations, getInventory } from "../api/storage";
import { cliLabel } from "../shared/format";
import { IconRefresh, IconX } from "../shared/icons";
import { vi } from "../shared/vi";
import { StorageTree } from "./StorageTree";
import { type Filter, formatBytes, groupBy, keyOf, type Sort, totals, visible } from "./tree";
import { useBusy } from "../shared/busy/useBusy";
import "./storage.css";

export function StoragePage({ onClose }: { onClose: () => void }) {
  const [items, setItems] = useState<Conversation[] | null>(null);
  const [filter, setFilter] = useState<Filter>("all");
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
    } catch {
      setNotice(s.failed);
      setPreview(null);
    }
  };

  const select = (keys: string[], on: boolean) => {
    setPreview(null);
    setSelected((prev) => {
      const next = new Set(prev);
      for (const k of keys) if (on) next.add(k); else next.delete(k);
      return next;
    });
  };

  const ready = preview?.filter((r) => r.ok) ?? [];
  return createPortal(
    <div className="st-page" role="dialog" aria-modal="true" aria-label={s.title}>
      <header className="st-head">
        <h2>{s.title}</h2>
        <button type="button" className="btn icon ghost" aria-label={vi.quota.refresh} aria-busy={busy === "load"} disabled={!!busy} onClick={() => void run("load", load)}><IconRefresh /></button>
        <button type="button" className="btn icon ghost" aria-label={vi.app.close} onClick={onClose}><IconX /></button>
      </header>
      <div className="st-cards">
        {groupBy(items ?? [], (c) => c.cli).map(([cli, rows]) => (
          <div key={cli} className="st-card">
            <span className={`dot c-${cli}`} /> {cliLabel(rows[0].cli)}
            <b>{formatBytes(totals(rows).bytes)}</b>
            <small>{s.count(rows.length)} · {s.orphans(totals(rows).orphans)}</small>
          </div>
        ))}
      </div>
      <div className="st-tools">
        {(["all", "orphan", "old"] as const).map((f) => (
          <button key={f} type="button" className="ctl" aria-pressed={filter === f} onClick={() => setFilter(f)}>{s[f]}</button>
        ))}
        <button type="button" className="ctl" onClick={() => setSort(sort === "size" ? "age" : "size")}>
          {sort === "size" ? s.bySize : s.byAge}
        </button>
      </div>
      {notice && <p className="st-notice" role="status">{notice}</p>}
      {items === null ? <p className="empty">{s.loading}</p> : (
        visible(items, filter, sort).length === 0 ? <p className="empty">{s.empty}</p> : (
          <StorageTree items={visible(items, filter, sort)} selected={selected} unlocked={unlocked}
            onSelect={select} onUnlock={(k) => setUnlocked((u) => new Set(u).add(k))} />
        )
      )}
      {targets.length > 0 && (
        <footer className="st-foot">
          {preview === null ? (
            <>
              <span>{s.selected(targets.length, formatBytes(totals(targets).bytes))}</span>
              <button type="button" className="btn primary" aria-busy={busy === "review"} disabled={!!busy} onClick={() => void run("review", () => submit(true))}>{s.review}</button>
            </>
          ) : (
            <>
              <span>
                <b>{s.confirmTitle(ready.length, formatBytes(ready.reduce((n, r) => n + r.bytes, 0)))}</b>
                <small>{s.confirmNote}</small>
                <span className="st-names">
                  {ready.map((r) => <small key={`${r.cli}:${r.native_id}`}>{cliLabel(r.cli)} · {targets.find((c) => c.native_id === r.native_id)?.title}</small>)}
                </span>
                {preview.filter((r) => !r.ok).map((r) => <small key={r.native_id}>{r.native_id.slice(0, 8)}: {r.error}</small>)}
              </span>
              <button type="button" className="ctl" onClick={() => setPreview(null)}>{vi.app.cancel}</button>
              <button type="button" className="btn primary st-danger" aria-busy={busy === "confirm"} disabled={!!busy || !ready.length} onClick={() => void run("confirm", () => submit(false))}>{s.confirm}</button>
            </>
          )}
        </footer>
      )}
    </div>,
    document.body,
  );
}
