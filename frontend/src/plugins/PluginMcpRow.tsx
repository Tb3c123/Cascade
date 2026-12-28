import { useState } from "react";
import type { McpProbe } from "../mcp/api";
import { toolCount } from "../mcp/compatModel";
import { errText } from "../mcp/parts";
import { type PluginItem, setPluginMcp, testPluginMcp } from "./api";
import { isApproved, mcpClis, mcpStateKind } from "./model";
import { pluginVi as t } from "./text";

/** Một MCP con trong thẻ plugin: trạng thái, Duyệt & Bật hoặc Tắt, Kiểm tra khi đã duyệt. */
export function PluginMcpRow({ plugin, server, onDone, onApprove }: {
  plugin: PluginItem; server: string; onDone: (items: PluginItem[]) => void; onApprove: () => void;
}) {
  const state = plugin.mcp_states?.[server];
  const kind = mcpStateKind(state);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [probe, setProbe] = useState<McpProbe | null>(null);
  const run = async (fn: () => Promise<void>) => {
    setBusy(true);
    setError("");
    try { await fn(); } catch (e) { setError(errText(e)); }
    setBusy(false);
  };
  const off = () => run(async () => {
    if (state) onDone(await setPluginMcp(plugin.id, server, { enabled: false, clis: mcpClis(state.clis), approve_hash: state.current_hash ?? "" }));
  });
  const test = () => run(async () => { setProbe(null); setProbe(await testPluginMcp(plugin.id, server)); });
  return (
    <li className="plg-mcp">
      <div className="plg-row"><code>{server}</code><span className="plg-gap" /><span className={`plg-state is-${kind}`}>{t.state[kind]}</span></div>
      <div className="plg-row">
        {state && kind === "on" && <button type="button" className="btn ghost plg-btn" disabled={busy} onClick={off}>{t.turnOff}</button>}
        {state && (kind === "off" || kind === "reapprove") && <button type="button" className="btn ghost plg-btn" disabled={busy} onClick={onApprove}>{t.approve}</button>}
        {isApproved(state) && kind !== "unsupported" && <button type="button" className="btn ghost plg-btn" disabled={busy} onClick={test}>{busy ? t.testing : t.test}</button>}
      </div>
      {state && !state.supported && state.reason && <span className="plg-dim">{state.reason}</span>}
      {probe && <span className={probe.ok ? "cb-ok" : "plg-error"} role="status">{probe.ok ? t.testOk(toolCount(probe.tools)) : probe.error ?? t.failed}</span>}
      {error && <span className="plg-error" role="alert">{error}</span>}
    </li>
  );
}
