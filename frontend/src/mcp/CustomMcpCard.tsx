import { useState } from "react";
import type { McpCustom, McpExternal, McpProbe, McpUpdate } from "./api";
import { McpCompatBadges } from "./McpCompatBadges";
import { CliChips, errText, TestButton } from "./parts";
import { mcpVi as t } from "./text";

interface Props {
  item: McpCustom;
  external: McpExternal[] | undefined;
  onProbe: (id: string, probe: McpProbe) => void;
  onSave: (body: McpUpdate) => Promise<void>;
  onEdit: () => void;
  onDelete: () => Promise<void>;
}

/** Thẻ một MCP tùy chỉnh: Bật/Tắt, chọn CLI, Sửa, Kiểm tra, Xóa. Khóa chỉ hiện 4 ký tự cuối. */
export function CustomMcpCard({ item, external, onSave, onEdit, onDelete, onProbe }: Props) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const run = async (fn: () => Promise<void>) => {
    setBusy(true);
    setError("");
    try { await fn(); } catch (e) { setError(errText(e)); } finally { setBusy(false); }
  };
  const remove = () => { if (window.confirm(t.confirmDelete(item.name))) void run(onDelete); };
  const where = item.kind === "http" ? item.url : [item.command, ...item.args].join(" ");

  return (
    <article className={`mcp-card${item.enabled ? " on" : ""}`} aria-label={item.name}>
      <div className="mcp-head">
        <b>{item.name}</b>
        <span className="mcp-pill">{item.kind}</span>
        <span className="mcp-pill">{item.id}</span>
        <span className="mcp-gap" />
        <label className="mcp-switch">
          <input type="checkbox" checked={item.enabled} disabled={busy}
            onChange={(e) => void run(() => onSave({ enabled: e.target.checked }))} />
          {t.on}
        </label>
      </div>
      <code className="mcp-run">{where}</code>
      {item.takes_secret && <span className="mcp-dim">{item.hint ? t.keySaved(item.hint) : t.noKey}</span>}
      <CliChips value={item.clis} disabled={busy} onChange={(clis) => void run(() => onSave({ clis }))} />
      <McpCompatBadges id={item.id} item={item} clis={item.clis} external={external} />
      <TestButton id={item.id} onResult={onProbe}>
        <button type="button" className="btn ghost mcp-btn" disabled={busy} onClick={onEdit}>{t.edit}</button>
        <button type="button" className="btn ghost mcp-btn mcp-del" disabled={busy} onClick={remove}>{t.remove}</button>
      </TestButton>
      {error && <span className="cb-warn" role="alert">{error}</span>}
    </article>
  );
}
