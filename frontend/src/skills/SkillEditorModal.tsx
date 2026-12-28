import { useState } from "react";
import type { CustomSkillDetail, SkillCli } from "./api";
import { defaultSkillContent, skillText as t } from "./text";
const CLIS: SkillCli[] = ["agy", "claude", "codex"];
export function SkillEditorModal({ item, onClose, onSave }: { item: CustomSkillDetail | null; onClose: () => void; onSave: (slug: string, content: string, clis: SkillCli[]) => Promise<void> }) {
  const [slug, setSlug] = useState(item?.slug ?? "");
  const [content, setContent] = useState(item?.content ?? defaultSkillContent());
  const [clis, setClis] = useState<SkillCli[]>(item?.clis as SkillCli[] ?? CLIS);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const toggle = (cli: SkillCli) => setClis((v) => v.includes(cli) ? v.filter((x) => x !== cli) : [...v, cli]);
  const submit = async (e: React.FormEvent) => { e.preventDefault(); setBusy(true); setError(""); try { await onSave(slug.trim(), content, clis); onClose(); } catch { setError(t.error); } finally { setBusy(false); } };
  return <div className="skill-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}><form className="skill-modal skill-editor" role="dialog" aria-modal="true" aria-labelledby="skill-editor-title" onSubmit={submit}>
    <header className="skill-modal-head"><h2 id="skill-editor-title">{item ? "Sửa Skill" : "Tạo Skill"}</h2><button type="button" className="btn ghost" onClick={onClose} aria-label="Đóng">×</button></header>
    <label className="skill-field">Slug<input required pattern="[a-z0-9]+(?:-[a-z0-9]+)*" value={slug} onChange={(e) => setSlug(e.target.value)} placeholder="ten-skill"/></label>
    <fieldset className="skill-select"><legend>Cho phép CLI sử dụng</legend>{CLIS.map((cli) => <label key={cli}><input type="checkbox" checked={clis.includes(cli)} onChange={() => toggle(cli)}/>{cli}</label>)}</fieldset>
    <label className="skill-field skill-content">Nội dung SKILL.md<textarea required value={content} onChange={(e) => setContent(e.target.value)} spellCheck={false}/></label>
    {error && <p className="skill-error" role="alert">{error}</p>}<footer className="skill-modal-actions"><button type="button" className="btn ghost" onClick={onClose}>{t.cancel}</button><button className="btn primary" disabled={busy || !clis.length}>{busy ? t.loading : t.save}</button></footer>
  </form></div>;
}
