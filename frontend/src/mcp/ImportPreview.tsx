import type { McpImportPreview } from "./api";
import { type Pick, setPick } from "./importModel";
import { importVi as t } from "./text";

interface Props {
  preview: McpImportPreview;
  picks: Pick[];
  disabled: boolean;
  onPicks: (next: Pick[]) => void;
}

/** Bước 2: danh sách sẵn sàng nhập và danh sách bỏ qua / trùng mã. */
export function ImportPreview({ preview, picks, disabled, onPicks }: Props) {
  const pick = (key: string) => picks.find((x) => x.key === key);
  const check = (key: string, label: string) => (
    <input type="checkbox" aria-label={label} checked={pick(key)?.on ?? false} disabled={disabled}
      onChange={(e) => onPicks(setPick(picks, key, { on: e.target.checked }))} />
  );
  return (
    <>
      <h4 className="mcp-imp-title cb-ok">{t.ready(preview.ready.length)}</h4>
      <ul className="mcp-imp-list">
        {preview.ready.map((r) => (
          <li key={r.key}>
            {check(r.key, r.key)}
            <div className="mcp-imp-body">
              <b>{r.label || r.id}</b>
              <span className="mcp-dim">
                {[r.transport, r.env_keys.length ? t.env(r.env_keys.length) : "", r.has_header ? t.header : "", t.off].filter(Boolean).join(" · ")}
              </span>
              {r.ignored_fields.length > 0 && <span className="cb-warn">{t.ignored(r.ignored_fields.join(", "))}</span>}
              {r.token_warnings.length > 0 && (
                <span className="cb-warn">{t.token([...new Set(r.token_warnings.map((w) => w.location))].join(", "))}</span>
              )}
            </div>
            <span className="mcp-badge ok">{t.valid}</span>
          </li>
        ))}
      </ul>
      <h4 className="mcp-imp-title cb-warn">{t.skipped(preview.skipped.length)}</h4>
      <ul className="mcp-imp-list">
        {preview.skipped.map((s) => (
          <li key={s.key}>
            <div className="mcp-imp-body">
              <b>{s.key}</b>
              <span className="cb-warn">{s.reason}</span>
            </div>
            {s.can_rename && (
              <div className="mcp-imp-rename">
                <input className="mcp-key" aria-label={t.newId(s.key)} spellCheck={false} autoComplete="off" disabled={disabled}
                  value={pick(s.key)?.id ?? ""} onChange={(e) => onPicks(setPick(picks, s.key, { id: e.target.value }))} />
                <label className="mcp-chip">{check(s.key, `${t.rename} ${s.key}`)}{t.rename}</label>
              </div>
            )}
          </li>
        ))}
      </ul>
    </>
  );
}
