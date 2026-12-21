import type { McpExternal } from "./api";
import { mcpVi as t } from "./text";

/** Khối MCP cài ngoài Cascade (chỉ đọc): Tên, Kiểu, CLI đang có, nguồn rút gọn. */
export function ExternalMcp({ items, scanning, onRescan }: { items: McpExternal[] | undefined; scanning: boolean; onRescan: () => void }) {
  return (
    <section className="mcp-section" aria-labelledby="mcp-ext-title">
      <div className="mcp-head">
        <h3 id="mcp-ext-title" className="mcp-title">{t.externalTitle}</h3>
        <span className="mcp-gap" />
        <button type="button" className="btn ghost mcp-btn" disabled={scanning} onClick={onRescan}>
          {scanning ? t.scanning : t.rescan}
        </button>
      </div>
      <p className="mcp-dim">{t.externalIntro}</p>
      {items && items.length === 0 && <p className="mcp-dim">{t.externalEmpty}</p>}
      {items && items.length > 0 && (
        <ul className="mcp-ext">
          {items.map((x) => (
            <li key={x.name} className="mcp-row">
              <b>{x.name}</b>
              <span className="mcp-pill">{x.kind}</span>
              {x.clis.map((c) => <span key={c} className="mcp-pill mcp-cli">{c}</span>)}
              <code className="mcp-src" title={x.source}>{x.source}</code>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
