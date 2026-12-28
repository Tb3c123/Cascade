import { useState } from "react";
import { errText } from "../mcp/parts";
import { deletePlugin, patchPlugin, type PluginItem, type PluginUpdatePreview, previewPluginUpdate } from "./api";
import { shortSha, shortUrl, SKILL_CLIS, toggle } from "./model";
import { PluginMcpApproveModal } from "./PluginMcpApproveModal";
import { PluginMcpRow } from "./PluginMcpRow";
import { PluginUpdateModal } from "./PluginUpdateModal";
import { pluginVi as t } from "./text";

export function PluginCard({ item, onDone }: { item: PluginItem; onDone: (items: PluginItem[]) => void }) {
  const m = item.manifest;
  const [busy, setBusy] = useState<"" | "save" | "check">("");
  const [error, setError] = useState("");
  const [approve, setApprove] = useState("");
  const [update, setUpdate] = useState<PluginUpdatePreview | null>(null);
  const run = async (kind: "save" | "check", fn: () => Promise<void>) => {
    setBusy(kind);
    setError("");
    try { await fn(); } catch (e) { setError(errText(e)); }
    setBusy("");
  };
  const patch = (body: { enabled?: boolean; clis?: string[] }) => void run("save", async () => onDone(await patchPlugin(item.id, body)));
  const check = () => void run("check", async () => setUpdate(await previewPluginUpdate(item.id)));
  const remove = () => { if (window.confirm(t.removeConfirm(m.name))) void run("save", async () => onDone(await deletePlugin(item.id))); };
  const skipped = [...m.ignored, m.symlinks_skipped && !m.ignored.some((x) => x.includes("symlink")) ? t.skipped(m.symlinks_skipped) : ""].filter(Boolean);
  return (
    <article className="plg-card" aria-label={m.name}>
      <header className="plg-row">
        <b>{m.name}</b><span className="plg-pill">SHA {shortSha(item.sha)}</span><span className="plg-gap" />
        <label className="plg-switch"><input type="checkbox" role="switch" aria-label={t.enabled} checked={item.enabled} disabled={!!busy} onChange={(e) => patch({ enabled: e.target.checked })} /></label>
      </header>
      <a className="plg-dim" href={item.url} target="_blank" rel="noreferrer noopener">{shortUrl(item.url)}</a>
      {m.partial && <span className="plg-partial">{t.partial}{skipped.length > 0 && ` · bỏ qua ${skipped.join(", ")}`}</span>}
      {m.description && <p className="plg-desc">{m.description}</p>}
      <div className="plg-chips" role="group" aria-label={t.clis}>
        {SKILL_CLIS.map((c) => <label key={c} className="plg-chip">
          <input type="checkbox" checked={item.clis.includes(c)} disabled={!!busy} onChange={() => patch({ clis: toggle(item.clis, c) })} />{c}
        </label>)}
        <span className="plg-dim">{t.skills(m.skills.length)}</span>
      </div>
      {m.mcp.length > 0 && <details className="plg-mcps" open>
        <summary>{t.mcp(m.mcp.length)}</summary>
        <ul>{m.mcp.map((s) => <PluginMcpRow key={s.name} plugin={item} server={s.name} onDone={onDone} onApprove={() => setApprove(s.name)} />)}</ul>
      </details>}
      <footer className="plg-foot">
        <button type="button" className="btn ghost plg-btn" disabled={!!busy} onClick={check}>{busy === "check" ? t.checking : t.update}</button>
        <button type="button" className="btn ghost plg-btn plg-del" disabled={!!busy} onClick={remove}>{t.remove}</button>
      </footer>
      {error && <span className="plg-error" role="alert">{error}</span>}
      {approve && <PluginMcpApproveModal plugin={item} server={approve} onDone={onDone} onClose={() => setApprove("")} />}
      {update && <PluginUpdateModal plugin={item} preview={update} onDone={onDone} onClose={() => setUpdate(null)} />}
    </article>
  );
}
