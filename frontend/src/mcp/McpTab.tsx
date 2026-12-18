import { useEffect, useState } from "react";
import { getMcp, type McpUpdate, type McpView, updateMcp } from "./api";
import { McpCard } from "./McpCard";
import { mcpVi as t } from "./text";
import "./mcp.css";

/** Tab MCP trong Cài đặt: lưu ngay từng thay đổi, không dùng nút Lưu chung của hộp. */
export function McpTab() {
  const [view, setView] = useState<McpView | null>(null);
  const [error, setError] = useState(false);
  useEffect(() => { getMcp().then(setView, () => setError(true)); }, []);
  if (error) return <p className="cb-warn">{t.loadFailed}</p>;
  if (!view) return null;
  const save = async (id: string, body: McpUpdate) => setView(await updateMcp(id, body));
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
      <div className="mcp-grid">
        {view.items.map((item) => <McpCard key={item.id} item={item} onSave={(body) => save(item.id, body)} />)}
      </div>
      <p className="mcp-dim">{t.agyNote}</p>
    </div>
  );
}
