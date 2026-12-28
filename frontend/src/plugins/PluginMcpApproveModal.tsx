import { useState } from "react";
import { ApiError } from "../api/client";
import { errText } from "../mcp/parts";
import { getPlugins, type PluginItem, setPluginMcp } from "./api";
import { filledInputs, mcpClis, missingInputs, PLUGIN_MCP_CLIS, shortSha, toggle } from "./model";
import { PluginModal } from "./PluginModal";
import { pluginVi as t } from "./text";

/** Hộp duyệt MCP: hiện đủ định nghĩa và hash trước khi bật; 409 thì tải lại để xem bản mới. */
export function PluginMcpApproveModal({ plugin, server, onDone, onClose }: {
  plugin: PluginItem; server: string; onDone: (items: PluginItem[]) => void; onClose: () => void;
}) {
  const def = plugin.manifest.mcp.find((m) => m.name === server);
  const state = plugin.mcp_states?.[server];
  const [clis, setClis] = useState<string[]>(() => (state?.clis.length ? mcpClis(state.clis) : [...PLUGIN_MCP_CLIS]));
  const [values, setValues] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  if (!def || !state) return null;
  const hash = state.current_hash;
  const blocked = busy || !hash || !state.supported || !clis.length || missingInputs(state, values).length > 0;
  const submit = async () => {
    if (blocked || !hash) return;
    setBusy(true);
    setError("");
    try {
      onDone(await setPluginMcp(plugin.id, server, { enabled: true, clis: mcpClis(clis), approve_hash: hash, inputs: filledInputs(values) }));
      onClose();
    } catch (e) {
      if (e instanceof ApiError && e.status === 409) {
        setError(t.hashChanged);
        await getPlugins().then(onDone, () => {});
      } else setError(errText(e));
      setBusy(false);
    }
  };
  const lines = [
    def.command && `command: ${def.command}`, def.args.length > 0 && `args: ${JSON.stringify(def.args)}`, def.url && `url: ${def.url}`,
    def.env_keys.length > 0 && `env: ${def.env_keys.join(", ")}`, def.header_keys.length > 0 && `headers: ${def.header_keys.join(", ")}`,
    `source: ${def.source}`, `sha: ${plugin.sha}`, `current_hash: ${state.current_hash}`,
  ].filter(Boolean).join("\n");
  return (
    <PluginModal title={t.approveTitle(server)} onClose={onClose} onSubmit={() => void submit()}
      foot={<>
        <span className="plg-gap" />
        <button type="button" className="btn ghost plg-btn" onClick={onClose}>{t.cancel}</button>
        <button type="submit" className="btn primary plg-btn" disabled={blocked}>{t.confirm}</button>
      </>}>
      <p className="plg-alert">{t.danger}</p>
      <div className="plg-row"><span className="plg-dim">{t.command}</span><span className="plg-gap" /><span className="plg-pill">SHA {shortSha(plugin.sha)}</span></div>
      <pre className="plg-code">{lines}</pre>
      {state.unpinned_npx && <p className="plg-alert">{t.npx}</p>}
      {!state.supported && <p className="plg-error">{state.reason}</p>}
      {state.required_inputs.map((k) => <label key={k} className="plg-field">
        <code>{`\${${k}}`}</code>
        <input type="password" autoComplete="new-password" disabled={busy} value={values[k] ?? ""}
          placeholder={state.set_inputs.includes(k) ? "•••" : ""} onChange={(e) => setValues((v) => ({ ...v, [k]: e.target.value }))} />
      </label>)}
      {state.required_inputs.length > 0 && <span className="plg-dim">{t.inputNote}</span>}
      <div className="plg-chips" role="group" aria-label={t.applyFor}>
        <span className="plg-dim">{t.applyFor}</span>
        {PLUGIN_MCP_CLIS.map((c) => <label key={c} className="plg-chip">
          <input type="checkbox" checked={clis.includes(c)} disabled={busy} onChange={() => setClis((v) => toggle(v, c))} />{c}
        </label>)}
        <span className="plg-dim">{t.agy}</span>
      </div>
      {error && <p className="plg-error" role="alert">{error}</p>}
    </PluginModal>
  );
}
