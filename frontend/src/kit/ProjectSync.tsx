import { useCallback, useEffect, useState } from "react";
import { ApiError } from "../api/client";
import { useBusy } from "../shared/busy/useBusy";
import { getKitProjects, type ProjectsReport, syncKitProjects, touched } from "./api";
import { kitVi as t } from "./text";

const SHOW = 6;

/** So luật trong từng dự án với kit; `rev` đổi (sau khi Cập nhật) thì đọc lại. */
export function ProjectSync({ rev }: { rev: number }) {
  const [rep, setRep] = useState<ProjectsReport | null>(null);
  const [notice, setNotice] = useState("");
  const [busy, run] = useBusy();

  const load = useCallback(async () => {
    try { setRep(await getKitProjects()); } catch (e) { setNotice(e instanceof ApiError && e.message ? e.message : t.failed); }
  }, []);
  useEffect(() => { void run("load", load); }, [load, run, rev]);

  const sync = () => void run("sync", async () => {
    try { setNotice(t.synced(touched(await syncKitProjects()))); } catch (e) { setNotice(e instanceof ApiError && e.message ? e.message : t.failed); }
    await load();
  });

  const stale = rep?.projects.filter((p) => p.changed.length > 0) ?? [];
  return (
    <section aria-label={t.projects} aria-busy={busy === "load"}>
      <h3>{t.projects}</h3>
      <span className="kit-dim">{t.projectsIntro}</span>
      {notice && <span role="status">{notice}</span>}
      {!rep ? <span className="kit-dim">{t.projectsLoading}</span> : !rep.available ? <span className="kit-dim">{t.noBridge}</span> : (
        <>
          <span className={stale.length ? "kit-warn" : undefined}>{stale.length ? t.someDrift(stale.length) : t.allInSync(rep.projects.length)}</span>
          <ul className="kit-files">
            {rep.projects.map((p) => (
              <li key={p.dir} title={p.changed.join("\n") || undefined}>
                <code>{p.changed.length ? "M" : "✓"}</code> {p.name}
                <span className="kit-dim"> · {p.changed.length ? `${t.drift(p.changed.length)}: ${p.changed.slice(0, SHOW).join(", ")}${p.changed.length > SHOW ? "…" : ""}` : t.inSync}</span>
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
