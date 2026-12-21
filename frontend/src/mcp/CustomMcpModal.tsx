import { type FormEvent, type KeyboardEvent, useState } from "react";
import { createPortal } from "react-dom";
import { MCP_CLIS, type McpCustom, type McpCustomIn } from "./api";
import { CliChips, errText } from "./parts";
import { modalVi as t } from "./text";

interface Props {
  item: McpCustom | null;
  onSave: (body: McpCustomIn) => Promise<void>;
  onClose: () => void;
}

const lines = (s: string) => s.split("\n").map((l) => l.trim()).filter(Boolean);
const toEnv = (s: string) =>
  Object.fromEntries(lines(s).map((l) => { const i = l.indexOf("="); return i < 0 ? [l, ""] : [l.slice(0, i).trim(), l.slice(i + 1)]; }));

/** Hộp thêm/sửa MCP tùy chỉnh. Tự vẽ lớp phủ qua portal (không dùng Modal chung) để Esc chỉ đóng hộp này, không đóng Cài đặt. */
export function CustomMcpModal({ item, onSave, onClose }: Props) {
  const [f, setF] = useState(() => ({
    id: item?.id ?? "", name: item?.name ?? "", kind: item?.kind ?? "http", url: item?.url ?? "",
    command: item?.command ?? "", args: (item?.args ?? []).join("\n"),
    env: Object.entries(item?.env ?? {}).map(([k, v]) => `${k}=${v}`).join("\n"),
    header: item?.secret_header ?? "Authorization", prefix: item?.secret_prefix ?? "Bearer ",
    secretEnv: item?.secret_env ?? "", secret: "", clear: false, enabled: item?.enabled ?? true,
    clis: item?.clis ?? MCP_CLIS,
  }));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const set = <K extends keyof typeof f>(k: K, v: (typeof f)[K]) => setF((o) => ({ ...o, [k]: v }));
  const http = f.kind === "http";

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError("");
    const body: McpCustomIn = {
      id: f.id.trim(), name: f.name.trim(), kind: f.kind, enabled: f.enabled, clis: f.clis, create: !item,
      ...(http
        ? { url: f.url.trim(), secret_header: f.header.trim() || null, secret_prefix: f.prefix }
        : { command: f.command.trim(), args: lines(f.args), env: toEnv(f.env), secret_env: f.secretEnv.trim() || null }),
      ...(f.secret.trim() ? { secret: f.secret.trim() } : {}),
      ...(f.clear ? { clear_secret: true } : {}),
    };
    try { await onSave(body); } catch (err) { setError(errText(err)); setBusy(false); }
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    onClose();
  };
  const field = (label: string, k: "id" | "name" | "url" | "command" | "header" | "prefix" | "secretEnv", extra = {}) => (
    <label className="mcp-field">
      <span>{label}</span>
      <input value={f[k]} spellCheck={false} autoComplete="off" onChange={(e) => set(k, e.target.value)} {...extra} />
    </label>
  );

  return createPortal(
    <div className="mcp-overlay" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <form className="mcp-modal" role="dialog" aria-modal="true" aria-labelledby="mcp-modal-title" onKeyDown={onKey} onSubmit={submit}>
        <h3 id="mcp-modal-title">{item ? t.titleEdit(item.name) : t.titleNew}</h3>
        <div className="mcp-pair">
          {field(t.id, "id", { disabled: !!item, required: true, pattern: "[a-z0-9_\\-]{2,32}", autoFocus: !item })}
          {field(t.name, "name", { autoFocus: !!item })}
        </div>
        <div className="mcp-row" role="radiogroup" aria-label={t.kind}>
          <span className="mcp-dim">{t.kind}</span>
          {(["http", "stdio"] as const).map((k) => (
            <label key={k} className="mcp-chip">
              <input type="radio" name="mcp-kind" checked={f.kind === k} onChange={() => set("kind", k)} />
              {k === "http" ? "HTTP" : "stdio"}
            </label>
          ))}
        </div>
        {http ? (
          <>
            {field(t.url, "url", { required: true, type: "url", placeholder: "https://…/mcp" })}
            <div className="mcp-pair">{field(t.header, "header")}{field(t.prefix, "prefix")}</div>
          </>
        ) : (
          <>
            {field(t.command, "command", { required: true, placeholder: "npx" })}
            <label className="mcp-field">
              <span>{t.args}</span>
              <textarea rows={3} spellCheck={false} value={f.args} onChange={(e) => set("args", e.target.value)} />
            </label>
            <label className="mcp-field">
              <span>{t.env}</span>
              <textarea rows={2} spellCheck={false} value={f.env} onChange={(e) => set("env", e.target.value)} />
            </label>
            {field(t.secretEnv, "secretEnv", { placeholder: "API_KEY" })}
          </>
        )}
        <label className="mcp-field">
          <span>{t.token}</span>
          <input type="password" autoComplete="new-password" spellCheck={false} value={f.secret}
            placeholder={item?.hint ? t.tokenKeep(item.hint) : ""} onChange={(e) => set("secret", e.target.value)} />
        </label>
        {item?.has_secret && (
          <label className="mcp-chip">
            <input type="checkbox" checked={f.clear} onChange={(e) => set("clear", e.target.checked)} />
            {t.tokenClear}
          </label>
        )}
        <CliChips value={f.clis} onChange={(v) => set("clis", v)} />
        <label className="mcp-chip">
          <input type="checkbox" checked={f.enabled} onChange={(e) => set("enabled", e.target.checked)} />
          {t.enabled}
        </label>
        {error && <span className="cb-warn" role="alert">{error}</span>}
        <div className="mcp-row mcp-end">
          <button type="button" className="btn ghost mcp-btn" onClick={onClose}>{t.cancel}</button>
          <button type="submit" className="btn mcp-btn" disabled={busy}>{t.save}</button>
        </div>
      </form>
    </div>,
    document.body,
  );
}
