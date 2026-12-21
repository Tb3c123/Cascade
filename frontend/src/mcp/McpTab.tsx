import { useCallback, useEffect, useState } from "react";
import {
  deleteCustomMcp, getMcp, type McpCustom, type McpCustomIn, type McpUpdate, type McpView, saveCustomMcp, updateMcp,
} from "./api";
import { CustomMcpCard } from "./CustomMcpCard";
import { CustomMcpModal } from "./CustomMcpModal";
import { ExternalMcp } from "./ExternalMcp";
import { McpCard } from "./McpCard";
import { mcpVi as t } from "./text";
import "./mcp.css";

/** Tab MCP trong Cài đặt: lưu ngay từng thay đổi, không dùng nút Lưu chung của hộp. */
export function McpTab() {
  const [view, setView] = useState<McpView | null>(null);
  const [error, setError] = useState(false);
  const [editing, setEditing] = useState<McpCustom | "new" | null>(null);
  const [scanning, setScanning] = useState(false);
  // Phản hồi sau khi lưu không kèm `external` (quét chậm): giữ kết quả quét cũ.
  const apply = useCallback((next: McpView) => setView((old) => ({ ...next, external: next.external ?? old?.external })), []);
  const rescan = useCallback(() => {
    setScanning(true);
    getMcp().then(apply, () => setError(true)).finally(() => setScanning(false));
  }, [apply]);
  useEffect(rescan, [rescan]);
  if (error) return <p className="cb-warn">{t.loadFailed}</p>;
  if (!view) return null;
  const save = async (id: string, body: McpUpdate) => apply(await updateMcp(id, body));
  const saveCustom = async (body: McpCustomIn) => { apply(await saveCustomMcp(body)); setEditing(null); };
  const remove = async (id: string) => apply(await deleteCustomMcp(id));
  return (
    <div className="mcp-tab">
      <p className="mcp-dim">{t.intro}</p>
      <div className="mcp-builtin">
        {view.builtin.map((b) => (
          <div key={b.id} className="mcp-row">
            <b>{b.name}</b>
            <span className="mcp-pill">{t.builtin}</span>
            <span className="mcp-dim">{b.purpose}</span>
            <span className={b.enabled ? "cb-ok" : "mcp-dim"}>{b.enabled ? t.builtinOn : t.builtinOff}</span>
          </div>
        ))}
      </div>
      {view.warnings?.map((w) => <p key={w} className="cb-warn" role="alert">{w}</p>)}
      <section className="mcp-section" aria-labelledby="mcp-custom-title">
        <div className="mcp-head">
          <h3 id="mcp-custom-title" className="mcp-title">{t.customTitle}</h3>
          <span className="mcp-gap" />
          <button type="button" className="btn ghost mcp-btn" onClick={() => setEditing("new")}>{t.add}</button>
        </div>
        {view.custom.length === 0 && <p className="mcp-dim">{t.customEmpty}</p>}
        <div className="mcp-grid">
          {view.custom.map((c) => (
            <CustomMcpCard key={c.id} item={c} onSave={(body) => save(c.id, body)}
              onEdit={() => setEditing(c)} onDelete={() => remove(c.id)} />
          ))}
        </div>
      </section>
      <section className="mcp-section" aria-labelledby="mcp-presets-title">
        <h3 id="mcp-presets-title" className="mcp-title">{t.presetsTitle}</h3>
        <div className="mcp-grid">
          {view.items.map((item) => <McpCard key={item.id} item={item} onSave={(body) => save(item.id, body)} />)}
        </div>
      </section>
      <p className="mcp-dim">{t.agyNote}</p>
      <ExternalMcp items={view.external} scanning={scanning} onRescan={rescan} />
      {editing && (
        <CustomMcpModal item={editing === "new" ? null : editing} onSave={saveCustom} onClose={() => setEditing(null)} />
      )}
    </div>
  );
}
