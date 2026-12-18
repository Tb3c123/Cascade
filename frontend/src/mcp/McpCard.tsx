import { type FormEvent, useState } from "react";
import { type McpCli, type McpItem, type McpProbe, type McpUpdate, testMcp } from "./api";
import { mcpVi as t } from "./text";

const CLIS: McpCli[] = ["agy", "claude", "codex"];
const errText = (e: unknown) => (e instanceof Error && e.message ? e.message : t.failed);

/** Một MCP gợi ý: bật/tắt, chọn CLI, khóa (chỉ hiện 4 ký tự cuối) và nút Kiểm tra. */
export function McpCard({ item, onSave }: { item: McpItem; onSave: (body: McpUpdate) => Promise<void> }) {
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [probe, setProbe] = useState<McpProbe | "running" | null>(null);

  const save = async (body: McpUpdate) => {
    setBusy(true);
    setError("");
    try { await onSave(body); } catch (e) { setError(errText(e)); } finally { setBusy(false); }
  };
  const saveKey = (e: FormEvent) => { e.preventDefault(); void save({ secret: key }).then(() => setKey("")); };
  const toggleCli = (cli: McpCli) =>
    save({ clis: item.clis.includes(cli) ? item.clis.filter((c) => c !== cli) : [...item.clis, cli] });
  const runTest = async () => {
    setProbe("running");
    try { setProbe(await testMcp(item.id)); } catch (e) { setProbe({ ok: false, tools: [], error: errText(e) }); }
  };
  const off = !item.available;

  return (
    <article className={`mcp-card${item.enabled ? " on" : ""}`} aria-label={item.name}>
      <div className="mcp-head">
        <b>{item.name}</b>
        <span className="mcp-pill">{item.kind}</span>
        <span className="mcp-gap" />
        <label className="mcp-switch">
          <input type="checkbox" checked={item.enabled} disabled={busy || off} onChange={(e) => save({ enabled: e.target.checked })} />
          {t.on}
        </label>
      </div>
      <span className="mcp-dim">{item.purpose}</span>
      <code className="mcp-run">{item.run}</code>
      <span className="mcp-dim">{t.needs}: {item.needs} · {t.license}: {item.license}</span>
      {off && <span className="cb-warn">{t.unavailable}</span>}
      <div className="mcp-row" role="group" aria-label={t.clis}>
        <span className="mcp-dim">{t.clis}</span>
        {CLIS.map((cli) => (
          <label key={cli} className="mcp-chip">
            <input type="checkbox" checked={item.clis.includes(cli)} disabled={busy} onChange={() => toggleCli(cli)} />
            {cli}
          </label>
        ))}
      </div>
      {item.secret_label && (
        <form className="mcp-row" onSubmit={saveKey}>
          <input className="mcp-key" type="password" autoComplete="off" spellCheck={false} value={key}
            placeholder={item.hint ? t.keySaved(item.hint) : item.secret_label} aria-label={item.secret_label}
            onChange={(e) => setKey(e.target.value)} />
          <button type="submit" className="btn ghost mcp-btn" disabled={busy || key.trim().length < 8}>{t.keySave}</button>
          {item.hint && <button type="button" className="btn ghost mcp-btn" disabled={busy} onClick={() => save({ clear_secret: true, enabled: item.secret_required ? false : undefined })}>{t.keyClear}</button>}
        </form>
      )}
      <div className="mcp-row">
        <button type="button" className="btn ghost mcp-btn" disabled={probe === "running" || off} onClick={runTest}>{t.test}</button>
        {probe === "running" && <span className="mcp-dim" role="status">{t.testing}</span>}
        {probe && probe !== "running" && (
          <span className={probe.ok ? "cb-ok" : "cb-warn"} role="status">
            {probe.ok ? t.testOk(probe.tools.length, probe.tools.slice(0, 6).join(", ")) : probe.error}
          </span>
        )}
      </div>
      {error && <span className="cb-warn" role="alert">{error}</span>}
    </article>
  );
}
