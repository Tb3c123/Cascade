import { useEffect, useMemo, useState } from "react";
import { ApiError } from "../api/client";
import { getKitLibrary, type KitLibraryData, type KitRemoteSkill, type KitSkill } from "./api";
import { kitVi as t } from "./text";

type Tab = "agents" | "skills" | "rules";
const TABS: Tab[] = ["agents", "skills", "rules"];

export function KitLibrary({ selectedPath, onOpen, onStats }: {
  selectedPath?: string;
  onOpen: (path: string, remote?: KitRemoteSkill) => void;
  onStats?: (s: { agents: number; skills: number; rules: number }) => void;
}) {
  const [lib, setLib] = useState<KitLibraryData | null>(null);
  const [error, setError] = useState("");
  const [tab, setTab] = useState<Tab>("skills");
  const [query, setQuery] = useState("");
  const [agent, setAgent] = useState("");

  useEffect(() => {
    getKitLibrary().then((d) => {
      setLib(d);
      onStats?.({ agents: d.agents.length, skills: d.skills.length, rules: d.rules.length });
    }, (e) => setError(e instanceof ApiError && e.message ? e.message : t.failed));
  }, [onStats]);

  const skills = useMemo(() => {
    const q = query.trim().toLowerCase();
    const all = lib?.skills ?? [];
    return q ? all.filter((s) => `${s.slug} ${s.summary} ${s.category}`.toLowerCase().includes(q)) : all;
  }, [lib, query]);

  if (!lib) return <section className="ds-card" aria-label={t.library}><h3>{t.library}</h3><span className="kit-dim">{error || t.loading}</span></section>;
  const full = (rel: string) => `${lib.kit_dir.replace(/\/+$/, "")}/${rel}`;
  const open = (rel: string) => onOpen(full(rel));
  const tile = (on: boolean) => ({ className: on ? "kit-tile is-active" : "kit-tile", "aria-current": on || undefined });
  const isRemote = (s: KitSkill) => s.source === "custom" || s.source === "plugin";
  const openSkill = (s: KitSkill) => isRemote(s) ? onOpen(s.path, { slug: s.slug, pluginId: s.plugin_id }) : open(s.path);
  const count: Record<Tab, number> = { agents: lib.agents.length, skills: lib.skills.length, rules: lib.rules.length };

  return (
    <section className="ds-card kit-lib-card" aria-label={t.library}>
      <div className="ds-card-head">
        <h3>{t.library}</h3>
        <div className="seg" role="radiogroup" aria-label={t.library}>
          {TABS.map((k, i) => (
            <button type="button" key={k} role="radio" aria-checked={tab === k} tabIndex={tab === k ? 0 : -1} onClick={() => setTab(k)}
              onKeyDown={(e) => {
                const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
                if (!step) return;
                e.preventDefault();
                const next = (i + step + TABS.length) % TABS.length;
                setTab(TABS[next]);
                e.currentTarget.parentElement?.querySelectorAll("button")[next]?.focus();
              }}>
              {t[k]} <span className="kit-num">{count[k]}</span>
            </button>
          ))}
        </div>
      </div>
      <span className="kit-dim">{t.libraryIntro}</span>
      {tab === "skills" && (
        <input className="kit-search" type="search" value={query} placeholder={t.search} aria-label={t.search} onChange={(e) => setQuery(e.target.value)} />
      )}
      {tab === "agents" && (
        <div className="kit-lib-grid">
          {lib.agents.map((a) => (
            <button key={a.id} type="button" {...tile(agent === a.id && !!lib.agents_doc && selectedPath === full(lib.agents_doc))} disabled={!lib.agents_doc} onClick={() => { if (!lib.agents_doc) return; setAgent(a.id); open(lib.agents_doc); }}>
              <div className="kit-tile-top"><b>{a.name}</b><span className="ds-pill">{a.group}</span></div>
              <code>{a.id}</code>
              <span className="kit-dim kit-clamp">{a.duty}</span>
            </button>
          ))}
        </div>
      )}
      {tab === "skills" && (skills.length === 0 ? <span className="kit-dim">{lib.skills.length ? t.noMatch : t.empty}</span> : (
        <div className="kit-lib-grid">
          {skills.map((s) => (
            <button key={s.slug} type="button" {...tile(selectedPath === (isRemote(s) ? s.path : full(s.path)))} disabled={!s.exists && !isRemote(s)} title={s.exists || isRemote(s) ? s.path : t.missing} onClick={() => openSkill(s)}>
              <div className="kit-tile-top"><code>{s.slug}</code><span className="ds-pill">{t.source[s.source ?? "system"]}</span>{!s.exists && !isRemote(s) && <span className="ds-pill is-warn">Thiếu</span>}</div>
              <span className="kit-dim kit-clamp">{s.summary}</span>
            </button>
          ))}
        </div>
      ))}
      {tab === "rules" && (lib.rules.length === 0 ? <span className="kit-dim">{t.empty}</span> : (
        <div className="kit-lib-grid">
          {lib.rules.map((d) => (
            <button key={d.path} type="button" {...tile(selectedPath === full(d.path))} onClick={() => open(d.path)}>
              <b>{d.title}</b>
              <code className="kit-dim">{d.path}</code>
            </button>
          ))}
        </div>
      ))}
    </section>
  );
}
