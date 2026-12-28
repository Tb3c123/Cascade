import { useCallback, useEffect, useMemo, useState } from "react";
import { ApiError } from "../api/client";
import { getSkill, getSkills, removeSkill, saveSkill, saveSkillSettings, updateSkill, type CustomSkillDetail, type CustomSkillItem, type SkillCli } from "./api";
import { SkillCard } from "./SkillCard";
import { SkillEditorModal } from "./SkillEditorModal";
import { SkillImportModal } from "./SkillImportModal";
import { PluginSection } from "../plugins/PluginSection";
import { filterSkills, skillText as t } from "./text";
import "./skills.css";
export function SkillsTab() {
  const [items, setItems] = useState<CustomSkillItem[]>([]); const [hint, setHint] = useState(false);
  const [query, setQuery] = useState(""); const [busy, setBusy] = useState(""); const [error, setError] = useState("");
  const [editor, setEditor] = useState<CustomSkillDetail | null | undefined>(undefined); const [importing, setImporting] = useState(false);
  const load = useCallback(async () => { try { const v = await getSkills(); setItems(v.items); setHint(v.index_hint); setError(""); } catch (e) { setError(e instanceof ApiError ? e.message : t.error); } }, []);
  useEffect(() => { void load(); }, [load]);
  const visible = useMemo(() => filterSkills(items, query), [items, query]);
  const patch = async (slug: string, body: { enabled?: boolean; clis?: SkillCli[] }) => { setBusy(slug); try { const v = await updateSkill(slug, body); setItems(v.items); } catch { setError(t.error); } finally { setBusy(""); } };
  const edit = async (item: CustomSkillItem) => { setBusy(item.slug); try { setEditor(await getSkill(item.slug)); } catch { setError(t.error); } finally { setBusy(""); } };
  const save = async (slug: string, content: string, clis: SkillCli[], source_url?: string) => { const v = await saveSkill({ slug, content, clis, source_url, create: !editor }); setItems(v.items); };
  const del = async (item: CustomSkillItem) => { if (!window.confirm(t.deleteConfirm(item.slug))) return; setBusy(item.slug); try { setItems((await removeSkill(item.slug)).items); } catch { setError(t.error); } finally { setBusy(""); } };
  const setIndex = async (value: boolean) => { setHint(value); try { setHint((await saveSkillSettings(value)).index_hint); } catch { setHint(!value); setError(t.error); } };
  return <section className="skills-tab" aria-label={t.title}>
    <header className="skills-head"><div><h2>{t.title}</h2><p>{t.intro}</p></div><div className="skills-head-actions"><button className="btn ghost" type="button" onClick={() => setImporting(true)}>{t.import}</button><button className="btn primary" type="button" onClick={() => setEditor(null)}>{t.create}</button></div></header>
    <label className="skill-index"><input type="checkbox" checked={hint} onChange={(e) => void setIndex(e.target.checked)}/><span>{t.index}</span></label>
    <input className="skill-search" type="search" value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t.search}/>
    {error && <p className="skill-error" role="alert">{error}</p>}
    {visible.length ? <div className="skills-grid">{visible.map((item) => <SkillCard key={item.slug} item={item} busy={busy === item.slug} onPatch={(v) => void patch(item.slug, v)} onEdit={() => void edit(item)} onDelete={() => void del(item)}/>)}</div> : <p className="skills-empty">{items.length ? t.noMatch : t.empty}</p>}
    <PluginSection />
    {editor !== undefined && <SkillEditorModal item={editor} onClose={() => setEditor(undefined)} onSave={(slug, content, clis) => save(slug, content, clis)}/>}
    {importing && <SkillImportModal onClose={() => setImporting(false)} onSave={(slug, content, source, clis) => save(slug, content, clis, source)}/>}
  </section>;
}
