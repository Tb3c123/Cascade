import { useState } from "react";
import { errText } from "../mcp/parts";
import { installPlugin, type PluginItem, type PluginPreview, previewPlugin } from "./api";
import { initialSlugs, SKILL_CLIS, slugsValid, toggle, validRepoUrl } from "./model";
import { PluginModal } from "./PluginModal";
import { PluginPreviewBody } from "./PluginPreviewBody";
import { pluginVi as t } from "./text";

export function PluginInstallModal({ onDone, onClose }: { onDone: (items: PluginItem[]) => void; onClose: () => void }) {
  const [url, setUrl] = useState("");
  const [preview, setPreview] = useState<PluginPreview | null>(null);
  const [slugs, setSlugs] = useState<Record<string, string>>({});
  const [clis, setClis] = useState<string[]>([...SKILL_CLIS]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const invalid = preview && !slugsValid(slugs) ? t.badSlug : !preview && url.trim() && !validRepoUrl(url) ? t.badUrl : "";
  const submit = async () => {
    if (busy || invalid || !url.trim()) return;
    setBusy(true);
    setError("");
    try {
      if (!preview) {
        const next = await previewPlugin(url.trim());
        setSlugs(initialSlugs(next.skills, next.conflicts));
        setPreview(next);
      } else {
        onDone(await installPlugin(preview.staging_id, clis, slugs));
        onClose();
      }
    } catch (e) { setError(errText(e)); }
    setBusy(false);
  };
  const back = () => { setPreview(null); setError(""); };
  const action = preview ? (busy ? t.installing : t.install) : busy ? t.previewing : t.preview;
  return (
    <PluginModal title={t.add.replace("+ ", "")} onClose={onClose} onSubmit={() => void submit()}
      foot={<>
        {preview && <button type="button" className="btn ghost plg-btn" disabled={busy} onClick={back}>{t.back}</button>}
        <span className="plg-gap" />
        <button type="button" className="btn ghost plg-btn" onClick={onClose}>{t.cancel}</button>
        <button type="submit" className="btn primary plg-btn" disabled={busy || !!invalid || !url.trim()}>{action}</button>
      </>}>
      <b className="plg-step">{preview ? t.step2 : t.step1}</b>
      {preview ? (
        <PluginPreviewBody preview={preview} slugs={slugs} clis={clis} disabled={busy}
          onSlug={(name, v) => setSlugs((s) => ({ ...s, [name]: v }))} onCli={(c) => setClis((v) => toggle(v, c))} />
      ) : (
        <label className="plg-field">
          <span>{t.url}</span>
          <input type="url" autoFocus autoComplete="off" spellCheck={false} disabled={busy} value={url}
            placeholder="https://github.com/owner/repo" onChange={(e) => setUrl(e.target.value)} />
        </label>
      )}
      {(error || invalid) && <p className="plg-error" role="alert">{error || invalid}</p>}
    </PluginModal>
  );
}
