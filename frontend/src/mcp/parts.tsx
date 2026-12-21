import { type ReactNode, useState } from "react";
import { MCP_CLIS, type McpCli, type McpProbe, testMcp } from "./api";
import { mcpVi as t } from "./text";

export const errText = (e: unknown) => (e instanceof Error && e.message ? e.message : t.failed);

/** Tick chọn CLI dùng MCP; trả danh sách mới qua `onChange`. */
export function CliChips({ value, disabled, onChange }: { value: McpCli[]; disabled?: boolean; onChange: (v: McpCli[]) => void }) {
  const toggle = (cli: McpCli) => onChange(value.includes(cli) ? value.filter((c) => c !== cli) : [...value, cli]);
  return (
    <div className="mcp-row" role="group" aria-label={t.clis}>
      <span className="mcp-dim">{t.clis}</span>
      {MCP_CLIS.map((cli) => (
        <label key={cli} className="mcp-chip">
          <input type="checkbox" checked={value.includes(cli)} disabled={disabled} onChange={() => toggle(cli)} />
          {cli}
        </label>
      ))}
    </div>
  );
}

/** Nút Kiểm tra: chạy thật `initialize` + `tools/list` ở backend, hiện số tool hoặc lỗi. */
export function TestButton({ id, disabled, children }: { id: string; disabled?: boolean; children?: ReactNode }) {
  const [probe, setProbe] = useState<McpProbe | "running" | null>(null);
  const run = async () => {
    setProbe("running");
    try { setProbe(await testMcp(id)); } catch (e) { setProbe({ ok: false, tools: [], error: errText(e) }); }
  };
  return (
    <div className="mcp-row">
      <button type="button" className="btn ghost mcp-btn" disabled={probe === "running" || disabled} onClick={run}>{t.test}</button>
      {children}
      {probe === "running" && <span className="mcp-dim" role="status">{t.testing}</span>}
      {probe && probe !== "running" && (
        <span className={probe.ok ? "cb-ok" : "cb-warn"} role="status">
          {probe.ok ? t.testOk(probe.tools.length, probe.tools.slice(0, 6).join(", ")) : probe.error}
        </span>
      )}
    </div>
  );
}
