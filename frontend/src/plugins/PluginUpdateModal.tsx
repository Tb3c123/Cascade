import { useState } from "react";
import { errText } from "../mcp/parts";
import { applyPluginUpdate, type PluginItem, type PluginUpdatePreview } from "./api";
import { shortSha, skillDiffRows } from "./model";
import { PluginModal } from "./PluginModal";
import { pluginVi as t } from "./text";

export function PluginUpdateModal({ plugin, preview, onDone, onClose }: {
  plugin: PluginItem; preview: PluginUpdatePreview; onDone: (items: PluginItem[]) => void; onClose: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const rows = skillDiffRows(preview.diff);
  const submit = async () => {
    if (busy || !preview.changed) return;
    setBusy(true);
    setError("");
    try {
      onDone(await applyPluginUpdate(plugin.id, preview.staging_id));
      onClose();
    } catch (e) { setError(errText(e)); setBusy(false); }
  };
  return (
    <PluginModal title={t.updateTitle(plugin.manifest.name)} onClose={onClose} onSubmit={() => void submit()}
      foot={<>
        <span className="plg-gap" />
        <button type="button" className="btn ghost plg-btn" onClick={onClose}>{preview.changed ? t.cancel : t.close}</button>
        {preview.changed && <button type="submit" className="btn primary plg-btn" disabled={busy}>{busy ? t.applying : t.apply}</button>}
      </>}>
      <div className="plg-row"><span className="plg-pill">{shortSha(preview.old_sha)}</span>→<span className="plg-pill">{shortSha(preview.new_sha)}</span></div>
      {!preview.changed ? <p className="plg-desc">{t.upToDate}</p> : <>
        {rows.length ? <ul className="plg-list">{rows.map((r) => <li key={r.sign + r.name}><code className={`plg-diff is-${r.sign === "+" ? "add" : r.sign === "-" ? "del" : "mod"}`}>{r.sign} {r.name}</code></li>)}</ul>
          : <p className="plg-desc">{t.noSkillChange}</p>}
        {preview.diff.mcp_changed.length > 0 && <p className="plg-alert">{t.mcpChanged(preview.diff.mcp_changed.join(", "))}</p>}
        {preview.ignored.length > 0 && <><h4>{t.ignored}</h4><ul className="plg-warn-list">{preview.ignored.map((x) => <li key={x}>{x}</li>)}</ul></>}
      </>}
      {error && <p className="plg-error" role="alert">{error}</p>}
    </PluginModal>
  );
}
