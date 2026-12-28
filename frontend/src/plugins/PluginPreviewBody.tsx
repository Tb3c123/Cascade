import type { PluginPreview } from "./api";
import { shortSha, shortUrl, SKILL_CLIS } from "./model";
import { pluginVi as t } from "./text";

interface Props {
  preview: PluginPreview; slugs: Record<string, string>; clis: string[]; disabled: boolean;
  onSlug: (name: string, v: string) => void; onCli: (cli: string) => void;
}

/** Bước 2 của hộp cài: SHA, skill (sửa slug khi trùng), MCP, mục bị bỏ qua, CLI mặc định. */
export function PluginPreviewBody({ preview: p, slugs, clis, disabled, onSlug, onCli }: Props) {
  return <>
    <div className="plg-row"><b>{p.name}</b><span className="plg-pill">SHA {shortSha(p.sha)}</span></div>
    <span className="plg-dim">{shortUrl(p.url)}</span>
    {p.description && <p className="plg-desc">{p.description}</p>}
    <h4>{t.skills(p.skills.length)}</h4>
    {p.skills.length > 0 && <ul className="plg-list">
      {p.skills.map((s) => {
        const hit = p.conflicts.find((c) => c.name === s.name);
        return <li key={s.name}>
          <b>{s.name}</b>
          <span className="plg-dim">{s.description}</span>
          {hit ? <label className="plg-field">
            <span className="plg-warn-text">{t.conflict(hit.reason)}</span>
            <input aria-label={t.slug(s.name)} value={slugs[s.name] ?? ""} disabled={disabled} spellCheck={false}
              onChange={(e) => onSlug(s.name, e.target.value)} />
          </label> : <code>{s.slug}</code>}
        </li>;
      })}
    </ul>}
    {p.mcp.length > 0 && <>
      <h4>{t.mcp(p.mcp.length)}</h4>
      <span className="plg-dim">{t.mcpOff}</span>
      <ul className="plg-list">{p.mcp.map((m) => <li key={m.name}><b>{m.name}</b><code>{m.url || [m.command, ...m.args].join(" ")}</code></li>)}</ul>
    </>}
    {p.ignored.length > 0 && <>
      <h4>{t.ignored}</h4>
      <ul className="plg-warn-list">{p.ignored.map((x) => <li key={x}>{x}</li>)}</ul>
    </>}
    <div className="plg-chips" role="group" aria-label={t.clis}>
      <span className="plg-dim">{t.clis}</span>
      {SKILL_CLIS.map((c) => <label key={c} className="plg-chip">
        <input type="checkbox" checked={clis.includes(c)} disabled={disabled} onChange={() => onCli(c)} />{c}
      </label>)}
    </div>
  </>;
}
