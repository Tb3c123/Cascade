import type { McpFromPlugin } from "./api";
import { mcpVi as t } from "./text";

/** Khối chỉ đọc "MCP từ Plugin": trạng thái và lối sang thẻ plugin. */
export function PluginMcpList({ items, onOpen }: { items: McpFromPlugin[]; onOpen: () => void }) {
  return (
    <section className="mcp-section" aria-labelledby="mcp-plugin-title">
      <h3 id="mcp-plugin-title" className="mcp-title">{t.pluginTitle}</h3>
      <ul className="mcp-ext">
        {items.map((x) => (
          <li key={x.id} className="mcp-row">
            <b>{x.name}</b>
            <span className={x.needs_reapprove ? "cb-warn" : x.enabled ? "cb-ok" : "mcp-dim"}>
              {x.needs_reapprove ? t.pluginWaiting : x.enabled ? t.pluginOn : t.pluginOff}
            </span>
            <span className="mcp-dim">{t.fromPlugin(x.plugin_name)}</span>
            <span className="mcp-gap" />
            <button type="button" className="btn ghost mcp-btn mcp-open" onClick={onOpen}>{t.openPlugin}</button>
          </li>
        ))}
      </ul>
    </section>
  );
}
