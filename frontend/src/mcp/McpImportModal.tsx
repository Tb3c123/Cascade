import { type FormEvent, type KeyboardEvent, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { applyMcpImport, type McpImportPreview, type McpView, previewMcpImport } from "./api";
import { ImportPreview } from "./ImportPreview";
import { chosenItems, initialPicks, type Pick, picksError } from "./importModel";
import { errText } from "./parts";
import { importVi as t } from "./text";
import "./mcp-import.css";

/** Hộp nhập JSON 2 bước. JSON chỉ nằm trong state: đóng hộp là gỡ component, không lưu ở đâu khác. */
export function McpImportModal({ onImported, onClose }: { onImported: (catalog: McpView) => void; onClose: () => void }) {
  const [json, setJson] = useState("");
  const [preview, setPreview] = useState<McpImportPreview | null>(null);
  const [picks, setPicks] = useState<Pick[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const box = useRef<HTMLFormElement>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  // Giữ tiêu điểm trong hộp khi đổi bước, để Esc không lọt sang hộp Cài đặt.
  useEffect(() => (preview || busy ? box.current : area.current)?.focus(), [preview, busy]);
  const items = chosenItems(picks);
  const invalid = preview ? picksError(items) : "";

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      if (!preview) {
        const next = await previewMcpImport(json);
        setPicks(initialPicks(next));
        setPreview(next);
      } else {
        onImported((await applyMcpImport(json, items)).catalog);
        setJson("");
        onClose();
      }
    } catch (err) { setError(errText(err)); }
    setBusy(false);
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    onClose();
  };
  const back = () => { setPreview(null); setError(""); };
  const blocked = busy || (preview ? !items.length || !!invalid : !json.trim());
  const action = preview ? (busy ? t.applying : t.apply(items.length)) : busy ? t.analyzing : t.analyze;

  return createPortal(
    <div className="mcp-overlay" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <form ref={box} tabIndex={-1} className="mcp-modal mcp-import" role="dialog" aria-modal="true" aria-labelledby="mcp-import-title"
        onKeyDown={onKey} onSubmit={submit}>
        <div className="mcp-head">
          <h3 id="mcp-import-title">{t.title}</h3>
          <span className="mcp-gap" />
          <button type="button" className="btn ghost mcp-btn" aria-label={t.close} onClick={onClose}>✕</button>
        </div>
        <div className="mcp-head">
          <b className="mcp-imp-step">{preview ? t.step2 : t.step1}</b>
          <span className="mcp-gap" />
          {preview && <span className="mcp-dim">{t.found(preview.ready.length + preview.skipped.length)}</span>}
        </div>
        {preview ? (
          <ImportPreview preview={preview} picks={picks} disabled={busy} onPicks={setPicks} />
        ) : (
          <label className="mcp-field">
            <span>{t.json}</span>
            <textarea ref={area} rows={12} spellCheck={false} autoComplete="off" disabled={busy} value={json}
              placeholder={'{ "mcpServers": { … } }'} onChange={(e) => setJson(e.target.value)} />
          </label>
        )}
        {(error || invalid) && <span className="cb-warn" role="alert">{error || invalid}</span>}
        <div className="mcp-row mcp-imp-foot">
          {preview && <button type="button" className="btn ghost mcp-btn" disabled={busy} onClick={back}>{t.back}</button>}
          <span className="mcp-gap" />
          <button type="submit" className="btn primary mcp-btn" disabled={blocked}>{action}</button>
        </div>
      </form>
    </div>,
    document.body,
  );
}
