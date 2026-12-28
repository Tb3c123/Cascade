import { useState } from "react";
import { fetchSkill, type SkillCli, type SkillCompat } from "./api";
import { skillText as t } from "./text";
const CLIS: SkillCli[] = ["agy", "claude", "codex"];
export function SkillImportModal({ onClose, onSave }: { onClose: () => void; onSave: (slug: string, content: string, source: string, clis: SkillCli[]) => Promise<void> }) {
  const [url, setUrl] = useState(""); const [slug, setSlug] = useState(""); const [content, setContent] = useState("");
  const [source, setSource] = useState(""); const [compat, setCompat] = useState<SkillCompat | null>(null); const [clis, setClis] = useState<SkillCli[]>(CLIS);
  const [busy, setBusy] = useState(false); const [error, setError] = useState("");
  const preview = async () => { setBusy(true); setError(""); try { const v = await fetchSkill(url.trim()); setSlug(v.suggested_slug); setContent(v.content); setSource(v.source_url); setCompat(v.compat); } catch { setError("Không tải được URL. Hãy dùng liên kết GitHub hợp lệ."); } finally { setBusy(false); } };
  const save = async () => { setBusy(true); try { await onSave(slug.trim(), content, source, clis); onClose(); } catch { setError(t.error); } finally { setBusy(false); } };
  const toggle = (cli: SkillCli) => setClis((v) => v.includes(cli) ? v.filter((x) => x !== cli) : [...v, cli]);
  return <div className="skill-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}><section className="skill-modal skill-import" role="dialog" aria-modal="true" aria-labelledby="skill-import-title">
    <header className="skill-modal-head"><h2 id="skill-import-title">{t.import}</h2><button type="button" className="btn ghost" onClick={onClose} aria-label="Đóng">×</button></header>
    {!compat ? <><p className="skill-modal-intro">Dán URL tệp `SKILL.md` từ github.com hoặc raw.githubusercontent.com.</p><label className="skill-field">URL GitHub<input type="url" value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://github.com/…"/></label><button type="button" className="btn primary skill-wide" disabled={!url.trim() || busy} onClick={() => void preview()}>{busy ? t.loading : "Tải xem trước"}</button></> : <>
      <label className="skill-field">Slug<input value={slug} onChange={(e) => setSlug(e.target.value)}/></label><div className={`skill-compat ${compat.valid && !compat.claude_only.length ? "is-valid" : "is-warn"}`}>{compat.valid && !compat.claude_only.length ? t.valid : t.warning}</div>
      {[...compat.warnings, ...compat.claude_only].map((w, i) => <p className="skill-warnings" key={`${w}-${i}`}>{w}</p>)}
      <fieldset className="skill-select"><legend>Cho phép CLI sử dụng</legend>{CLIS.map((cli) => <label key={cli}><input type="checkbox" checked={clis.includes(cli)} onChange={() => toggle(cli)}/>{cli}</label>)}</fieldset>
      <label className="skill-field skill-content">Nội dung SKILL.md<textarea value={content} onChange={(e) => setContent(e.target.value)} spellCheck={false}/></label><button type="button" className="btn primary skill-wide" disabled={busy || !slug.trim() || !clis.length} onClick={() => void save()}>{busy ? t.loading : t.save}</button>
    </>}{error && <p className="skill-error" role="alert">{error}</p>}</section></div>;
}
