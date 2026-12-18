import { useEffect, useMemo, useState } from "react";
import { ApiError } from "../api/client";
import { getKitLibrary, type KitLibraryData } from "./api";
import { kitVi as t } from "./text";

type Tab = "agents" | "skills" | "rules";
const TABS: Tab[] = ["agents", "skills", "rules"];

/** Chỉ xem: bấm một mục thì mở tệp trong kit ở tab bên phải. */
export function KitLibrary({ onOpen }: { onOpen: (path: string) => void }) {
  const [lib, setLib] = useState<KitLibraryData | null>(null);
  const [error, setError] = useState("");
  const [tab, setTab] = useState<Tab>("skills");
  const [query, setQuery] = useState("");

  useEffect(() => {
    getKitLibrary().then(setLib, (e) => setError(e instanceof ApiError && e.message ? e.message : t.failed));
  }, []);

  const skills = useMemo(() => {
    const q = query.trim().toLowerCase();
    const all = lib?.skills ?? [];
    return q ? all.filter((s) => `${s.slug} ${s.summary} ${s.category}`.toLowerCase().includes(q)) : all;
  }, [lib, query]);

  if (!lib) return <section aria-label={t.library}><h3>{t.library}</h3><span className="kit-dim">{error || t.loading}</span></section>;
  const open = (rel: string) => onOpen(`${lib.kit_dir.replace(/\/+$/, "")}/${rel}`);
  const count: Record<Tab, number> = { agents: lib.agents.length, skills: lib.skills.length, rules: lib.rules.length };

  return (
    <section aria-label={t.library}>
      <h3>{t.library}</h3>
      <span className="kit-dim">{t.libraryIntro}</span>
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
      {tab === "agents" && (
        <>
          <span className="kit-dim">{t.agentsNote(lib.agents.length)}</span>
          <ul className="kit-lib">
            {lib.agents.map((a) => (
              <li key={a.id}>
                <button type="button" disabled={!lib.agents_doc} onClick={() => lib.agents_doc && open(lib.agents_doc)}>
                  <span><b>{a.name}</b> <code>{a.id}</code></span>
                  <span className="kit-dim">{a.group} · {a.duty}</span>
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
      {tab === "skills" && (
        <>
          <input className="kit-search" type="search" value={query} placeholder={t.search} aria-label={t.search} onChange={(e) => setQuery(e.target.value)} />
          {skills.length === 0 ? <span className="kit-dim">{lib.skills.length ? t.noMatch : t.empty}</span> : (
            <ul className="kit-lib">
              {skills.map((s) => (
                <li key={s.slug}>
                  <button type="button" disabled={!s.exists} title={s.exists ? s.path : t.missing} onClick={() => open(s.path)}>
                    <code>{s.slug}</code>
                    <span className="kit-dim">{s.summary}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </>
      )}
      {tab === "rules" && (lib.rules.length === 0 ? <span className="kit-dim">{t.empty}</span> : (
        <ul className="kit-lib">
          {lib.rules.map((d) => (
            <li key={d.path}>
              <button type="button" onClick={() => open(d.path)}>
                <b>{d.title}</b>
                <span className="kit-dim">{d.path}</span>
              </button>
            </li>
          ))}
        </ul>
      ))}
    </section>
  );
}
