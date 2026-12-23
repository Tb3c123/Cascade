import { useCallback, useEffect, useState } from "react";
import { ApiError } from "../api/client";
import { useBusy } from "../shared/busy/useBusy";
import { IconRefresh } from "../shared/icons";
import { vi } from "../shared/vi";
import { KitLibrary } from "./KitLibrary";
import { KitReader } from "./KitReader";
import { KitSync } from "./KitSync";
import { commitKit, getKitStatus, type KitStatus, touched, updateKit } from "./api";
import { kitVi as t } from "./text";
import "../storage/storage.css";
import "./kit.css";

const VIEWS = [["library", t.viewLibrary], ["sync", t.viewSync]] as const;
const errText = (e: unknown) => (e instanceof ApiError && e.message ? e.message : t.failed);

export function KitPage() {
  const [view, setView] = useState<(typeof VIEWS)[number][0]>("library");
  const [history, setHistory] = useState<string[]>([]);
  const [st, setSt] = useState<KitStatus | null>(null);
  const [blocker, setBlocker] = useState<string | null>(null);
  const [notice, setNotice] = useState("");
  const [rev, setRev] = useState(0);
  const [libStat, setLibStat] = useState({ agents: 0, skills: 0, rules: 0 });
  const [busy, run] = useBusy();

  const load = useCallback(async () => {
    try {
      const r = await getKitStatus(true);
      setSt(r.status);
      setBlocker(r.update_blocker);
    } catch (e) { setNotice(errText(e)); }
  }, []);
  useEffect(() => { void run("load", load); }, [load, run]);

  const act = (key: string, job: () => Promise<string>) => void run(key, async () => {
    try { setNotice(await job()); } catch (e) { setNotice(errText(e)); }
    await load();
  });
  const pull = () => act("update", async () => {
    const r = await updateKit();
    setRev((n) => n + 1);
    if (!r.updated) return t.nothing;
    const synced = r.sync_error ? t.syncFailed(r.sync_error) : r.sync?.available ? t.synced(touched(r.sync)) : "";
    return `${t.updated(r.from, r.to, r.files)} ${synced}`.trim();
  });
  const push = (message: string, done: () => void) => act("commit", async () => {
    const local = !st?.remote;
    const r = await commitKit(message, !local);
    done();
    if (local) return t.committedLocal(r.commit, r.files);
    return r.push_error ? t.pushFailed(r.commit, r.push_error) : t.committed(r.commit, r.files);
  });

  return (
    <div className="st-page" role="region" aria-label={t.title}>
      <div className={view === "library" ? "ds-wrap kit-wrap is-library" : "ds-wrap kit-wrap"}>
        <header className="st-head">
          <div className="ds-title">
            <h2>{t.title}</h2>
            {st && <span className="ds-pill">{t.branch(st.branch, st.head)}</span>}
          </div>
          <button type="button" className="btn icon ghost" aria-label={vi.quota.refresh} aria-busy={busy === "load"} disabled={!!busy} onClick={() => void run("load", load)}><IconRefresh /></button>
        </header>
        <p className="kit-dim">{t.intro}</p>
        <div className="seg kit-tabs" role="tablist" aria-label={t.views}>
          {VIEWS.map(([id, label]) => (
            <button key={id} type="button" role="tab" aria-selected={view === id} onClick={() => setView(id)}>{label}</button>
          ))}
        </div>
        {notice && <p className="st-notice ds-banner" role="status">{notice}</p>}
        <div className={history.length ? "kit-split has-file" : "kit-split"} role="tabpanel" aria-label={t.viewLibrary} hidden={view !== "library"}>
          <KitLibrary selectedPath={history[history.length - 1]} onOpen={(path) => setHistory([path])} onStats={setLibStat} />
          <KitReader key={rev} history={history} onHistory={setHistory} />
        </div>
        <div className="kit-scroll" role="tabpanel" aria-label={t.viewSync} hidden={view !== "sync"}>
          {st ? <KitSync st={st} blocker={blocker} busy={busy} rev={rev} libStat={libStat} onPull={pull} onCommit={push} />
            : <p className="empty">{notice ? t.failed : t.loading}</p>}
        </div>
      </div>
    </div>
  );
}
