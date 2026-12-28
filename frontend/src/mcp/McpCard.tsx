import { type FormEvent, useState } from "react";
import type { McpExternal, McpItem, McpProbe, McpUpdate } from "./api";
import { McpCompatBadges } from "./McpCompatBadges";
import { CliChips, errText, TestButton } from "./parts";
import { mcpVi as t } from "./text";

interface Props {
  item: McpItem;
  external: McpExternal[] | undefined;
  onSave: (body: McpUpdate) => Promise<void>;
  onProbe: (id: string, probe: McpProbe) => void;
}

/** Một MCP gợi ý: bật/tắt, chọn CLI, khóa (chỉ hiện 4 ký tự cuối) và nút Kiểm tra. */
export function McpCard({ item, external, onSave, onProbe }: Props) {
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const save = async (body: McpUpdate) => {
    setBusy(true);
    setError("");
    try { await onSave(body); } catch (e) { setError(errText(e)); } finally { setBusy(false); }
  };
  const saveKey = (e: FormEvent) => { e.preventDefault(); void save({ secret: key }).then(() => setKey("")); };
  const off = !item.available;

  return (
    <article className={`mcp-card${item.enabled ? " on" : ""}`} aria-label={item.name}>
      <div className="mcp-head">
        <b>{item.name}</b>
        <span className="mcp-pill">{item.kind}</span>
        <span className="mcp-gap" />
        <label className="mcp-switch">
          <input type="checkbox" checked={item.enabled} disabled={busy || off} onChange={(e) => save({ enabled: e.target.checked })} />
          {t.on}
        </label>
      </div>
      <span className="mcp-dim">{item.purpose}</span>
      <code className="mcp-run">{item.run}</code>
      <span className="mcp-dim">{t.needs}: {item.needs} · {t.license}: {item.license}</span>
      {off && <span className="cb-warn">{t.unavailable}</span>}
      <McpCompatBadges id={item.id} item={item} clis={item.clis} external={external} />
      <CliChips value={item.clis} disabled={busy} onChange={(clis) => save({ clis })} />
      {item.secret_label && (
        <form className="mcp-row" onSubmit={saveKey}>
          <input className="mcp-key" type="password" autoComplete="off" spellCheck={false} value={key}
            placeholder={item.hint ? t.keySaved(item.hint) : item.secret_label} aria-label={item.secret_label}
            onChange={(e) => setKey(e.target.value)} />
          <button type="submit" className="btn ghost mcp-btn" disabled={busy || key.trim().length < 8}>{t.keySave}</button>
          {item.hint && <button type="button" className="btn ghost mcp-btn" disabled={busy} onClick={() => save({ clear_secret: true, enabled: item.secret_required ? false : undefined })}>{t.keyClear}</button>}
        </form>
      )}
      <TestButton id={item.id} disabled={off} onResult={onProbe} />
      {error && <span className="cb-warn" role="alert">{error}</span>}
    </article>
  );
}
