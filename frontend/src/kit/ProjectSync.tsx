import { useCallback, useEffect, useState } from "react";
import { ApiError } from "../api/client";
import { useBusy } from "../shared/busy/useBusy";
import { getKitProjects, type ProjectsReport, syncKitProjects, touched } from "./api";
import { kitVi as t } from "./text";

const SHOW = 4;

export function ProjectSync({ rev, onStats }: { rev: number; onStats?: (s: { total: number; stale: number }) => void }) {
  const [rep, setRep] = useState<ProjectsReport | null>(null);
  const [notice, setNotice] = useState("");
  const [busy, run] = useBusy();

  const load = useCallback(async () => {
    try {
      const r = await getKitProjects();
      setRep(r);
      onStats?.({ total: r.projects.length, stale: r.projects.filter((p) => p.changed.length > 0).length });
    } catch (e) { setNotice(e instanceof ApiError && e.message ? e.message : t.failed); }
  }, [onStats]);
  useEffect(() => { void run("load", load); }, [load, run, rev]);

  const sync = () => void run("sync", async () => {
    try { setNotice(t.synced(touched(await syncKitProjects()))); } catch (e) { setNotice(e instanceof ApiError && e.message ? e.message : t.failed); }
    await load();
  });

  const stale = rep?.projects.filter((p) => p.changed.length > 0) ?? [];
  return (
    <section className="ds-card" aria-label={t.projects} aria-busy={busy === "load"}>
      <div className="ds-card-head">
        <h3>{t.projects}</h3>
        {rep?.available && (
          <span className={`ds-pill ${stale.length ? "is-warn" : "is-ok"}`}>
            {stale.length ? `${stale.length} lệch` : t.allInSync(rep.projects.length)}
          </span>
        )}
      </div>
      <span className="kit-dim">{t.projectsIntro}</span>
      {notice && <span className="st-notice" role="status">{notice}</span>}
      {!rep ? <span className="kit-dim">{t.projectsLoading}</span> : !rep.available ? <span className="kit-dim">{t.noBridge}</span> : (
        <>
          <ul className="kit-proj-list">
            {rep.projects.map((p) => (
              <li key={p.dir} className="kit-proj-row" title={p.changed.join("\n") || undefined}>
                <span className={`ds-dot ${p.changed.length ? "is-warn" : "is-ok"}`} />
                <div className="kit-proj-info">
                  <b>{p.name}</b>
                  <span className="kit-dim">
                    {p.changed.length ? `${t.drift(p.changed.length)}: ${p.changed.slice(0, SHOW).join(", ")}${p.changed.length > SHOW ? "…" : ""}` : t.inSync}
                  </span>
                </div>
                <span className={`ds-pill ${p.changed.length ? "is-warn" : "is-ok"}`}>{p.changed.length ? "Lệch" : "Chuẩn"}</span>
              </li>
            ))}
          </ul>
          {stale.length > 0 && (
            <div className="kit-row">
              <button type="button" className="btn primary" aria-busy={busy === "sync"} disabled={!!busy} onClick={sync}>{t.sync}</button>
            </div>
          )}
        </>
      )}
    </section>
  );
}
