import { type ReactNode, useState } from "react";
import { MCP_CLIS, type McpCli, type McpProbe, testMcp } from "./api";
import { toolCount } from "./compatModel";
import { mcpVi as t } from "./text";

export const errText = (e: unknown) => (e instanceof Error && e.message ? e.message : t.failed);

/** Tick chọn CLI dùng MCP; trả danh sách mới qua `onChange`. */
export function CliChips({ value, disabled, onChange }: { value: McpCli[]; disabled?: boolean; onChange: (v: McpCli[]) => void }) {
  const toggle = (cli: McpCli) => onChange(value.includes(cli) ? value.filter((c) => c !== cli) : [...value, cli]);
  return (
    <div className="mcp-row mcp-chips" role="group" aria-label={t.clis}>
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

/** Chân thẻ: nút Kiểm tra chạy thật `initialize` + `tools/list` ở backend; kết quả được đưa lên qua `onResult`. */
export function TestButton({ id, disabled, onResult, children }: {
  id: string; disabled?: boolean; onResult: (id: string, probe: McpProbe) => void; children?: ReactNode;
}) {
  const [probe, setProbe] = useState<McpProbe | "running" | null>(null);
  const run = async () => {
    setProbe("running");
    try {
      const result = await testMcp(id);
      setProbe(result);
      onResult(id, result);
    } catch (e) { setProbe({ ok: false, tools: [], error: errText(e) }); }
  };
  const done = probe === "running" ? null : probe;
  const names = done && Array.isArray(done.tools) ? done.tools : [];
  return (
    <div className="mcp-foot">
      <div className="mcp-row">
        <button type="button" className="btn ghost mcp-btn" disabled={probe === "running" || disabled} onClick={run}>{t.test}</button>
        {children}
      </div>
      {probe === "running" && <span className="mcp-dim" role="status">{t.testing}</span>}
      {done && !done.ok && <span className="cb-warn" role="status">{done.error ?? t.failed}</span>}
      {done?.ok && (
        <span className="cb-ok" role="status">
          {t.testOk(toolCount(done.tools), names.slice(0, 6).join(", "))}
        </span>
      )}
    </div>
  );
}
