import type { CustomSkillItem, SkillCli } from "./api";
import { skillCompatLabel, skillText as t } from "./text";
const CLIS: SkillCli[] = ["agy", "claude", "codex"];

export function SkillCard({ item, busy, onEdit, onDelete, onPatch }: {
  item: CustomSkillItem; busy: boolean; onEdit: () => void; onDelete: () => void;
  onPatch: (body: { enabled?: boolean; clis?: SkillCli[] }) => void;
}) {
  const selected = item.clis as SkillCli[];
  const compatible = item.compat.valid && item.compat.claude_only.length === 0;
  const toggleCli = (cli: SkillCli) => onPatch({ clis: selected.includes(cli) ? selected.filter((x) => x !== cli) : [...selected, cli] });
  return <article className="skill-card">
    <header className="skill-card-head"><div className="skill-title"><code>{item.slug}</code><span className={`skill-compat ${compatible ? "is-valid" : "is-warn"}`}>{skillCompatLabel(compatible)}</span></div>
      <label className="skill-switch"><input type="checkbox" role="switch" checked={item.enabled} disabled={busy} onChange={(e) => onPatch({ enabled: e.target.checked })}/><span>{t.enabled}</span></label>
    </header>
    <div className="skill-cli-row" aria-label="CLI được dùng Skill">{CLIS.map((cli) => <label key={cli} className={`skill-cli ${cli}`}><input type="checkbox" checked={selected.includes(cli)} disabled={busy} onChange={() => toggleCli(cli)}/><span>{cli}</span></label>)}</div>
    <p className="skill-desc">{item.description || "Chưa có mô tả."}</p>
    {(item.compat.warnings.length > 0 || item.compat.claude_only.length > 0) && <ul className="skill-warnings">{[...item.compat.warnings, ...item.compat.claude_only].map((w, i) => <li key={`${w}-${i}`}>{w}</li>)}</ul>}
    <div className="skill-card-bottom"><div className="skill-actions"><button type="button" className="btn ghost" disabled={busy} onClick={onEdit}>{t.edit}</button><button type="button" className="btn ghost skill-delete" disabled={busy} onClick={onDelete}>{t.remove}</button></div></div>
  </article>;
}
