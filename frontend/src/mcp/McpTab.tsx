import { useCallback, useEffect, useState } from "react";
import {
  deleteCustomMcp, getMcp, type McpCustom, type McpCustomIn, type McpProbe, type McpUpdate, type McpView, saveCustomMcp, updateMcp,
} from "./api";
import { withForce } from "./compatModel";
import { CustomMcpCard } from "./CustomMcpCard";
import { CustomMcpModal } from "./CustomMcpModal";
import { ExternalMcp } from "./ExternalMcp";
import { McpCard } from "./McpCard";
import { McpImportModal } from "./McpImportModal";
import { PluginMcpList } from "./PluginMcpList";
import { ProjectMcpPanel } from "./ProjectMcpPanel";
import { withProbe } from "./probeState";
import { mcpVi as t } from "./text";
import "./mcp.css";
import "./mcp-cards.css";

type Jump = { onJump?: (tab: "skills") => void };

/** Tab MCP trong Cài đặt: chọn phạm vi toàn cục hoặc theo dự án. */
export function McpTab({ onJump }: Jump) {
  return <ProjectMcpPanel><GlobalMcp onJump={onJump} /></ProjectMcpPanel>;
}

/** Danh mục toàn cục: lưu ngay từng thay đổi, không dùng nút Lưu chung của hộp. */
function GlobalMcp({ onJump }: Jump) {
  const [view, setView] = useState<McpView | null>(null);
  const [error, setError] = useState(false);
  const [editing, setEditing] = useState<McpCustom | "new" | null>(null);
  const [importing, setImporting] = useState(false);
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
  const ask = (message: string) => window.confirm(message);
  const save = async (id: string, body: McpUpdate) => {
    const next = await withForce((force) => updateMcp(id, { ...body, force }), ask);
    if (next) apply(next);
  };
  const saveCustom = async (body: McpCustomIn) => {
    const next = await withForce((force) => saveCustomMcp({ ...body, force }), ask);
    if (!next) throw new Error(t.cancelled);
    apply(next);
    setEditing(null);
  };
  const probed = (id: string, probe: McpProbe) => setView((old) => old && withProbe(old, id, probe));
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
          <div className="mcp-row mcp-actions">
            <button type="button" className="btn primary mcp-btn" onClick={() => setImporting(true)}>{t.paste}</button>
            <button type="button" className="btn ghost mcp-btn" onClick={() => setEditing("new")}>{t.add}</button>
          </div>
        </div>
        {view.custom.length === 0 && <p className="mcp-dim">{t.customEmpty}</p>}
        <div className="mcp-grid">
          {view.custom.map((c) => (
            <CustomMcpCard key={c.id} item={c} external={view.external} onProbe={probed} onSave={(body) => save(c.id, body)}
              onEdit={() => setEditing(c)} onDelete={() => remove(c.id)} />
          ))}
        </div>
      </section>
      <section className="mcp-section" aria-labelledby="mcp-presets-title">
        <h3 id="mcp-presets-title" className="mcp-title">{t.presetsTitle}</h3>
        <div className="mcp-grid">
          {view.items.map((item) => (
            <McpCard key={item.id} item={item} external={view.external} onProbe={probed} onSave={(body) => save(item.id, body)} />
          ))}
        </div>
      </section>
      {!!view.plugin_mcp?.length && <PluginMcpList items={view.plugin_mcp} onOpen={() => onJump?.("skills")} />}
      <p className="mcp-dim">{t.agyNote}</p>
      <ExternalMcp items={view.external} scanning={scanning} onRescan={rescan} />
      {importing && <McpImportModal onImported={apply} onClose={() => setImporting(false)} />}
      {editing && (
        <CustomMcpModal item={editing === "new" ? null : editing} onSave={saveCustom} onClose={() => setEditing(null)} />
      )}
    </div>
  );
}
