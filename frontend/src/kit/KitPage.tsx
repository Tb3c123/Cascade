import { useCallback, useEffect, useState } from "react";
import { ApiError } from "../api/client";
import { KitLibrary } from "./KitLibrary";
import { KitReader } from "./KitReader";
import { KitSync } from "./KitSync";
import { KitUpdateBar } from "./KitUpdateBar";
import { getKitStatus, type KitRemoteSkill, type KitStatus } from "./api";
import { kitVi as t } from "./text";
import "../storage/storage.css";
import "./kit.css";

const VIEWS = [["library", t.viewLibrary], ["sync", t.viewSync]] as const;
const errText = (e: unknown) => e instanceof ApiError && e.message ? e.message : t.failed;

export function KitPage() {
  const [view, setView] = useState<(typeof VIEWS)[number][0]>("library");
  const [history, setHistory] = useState<string[]>([]);
  const [remote, setRemote] = useState<KitRemoteSkill | undefined>();
  const [st, setSt] = useState<KitStatus | null>(null);
  const [notice, setNotice] = useState("");
  const [rev, setRev] = useState(0);
  const [libStat, setLibStat] = useState({ agents: 0, skills: 0, rules: 0 });
  const load = useCallback(async () => {
    try { setSt(await getKitStatus()); } catch (e) { setNotice(errText(e)); }
  }, []);
  useEffect(() => { void load(); }, [load]);

  return (
    <div className="st-page" role="region" aria-label={t.title}>
      <div className={view === "library" ? "ds-wrap kit-wrap is-library" : "ds-wrap kit-wrap"}>
        <header className="st-head"><div className="ds-title"><h2>{t.title}</h2></div></header>
        <p className="kit-dim">{t.intro}</p>
        <KitUpdateBar status={st} onStatus={setSt} onUpdated={() => setRev((n) => n + 1)} />
        <div className="seg kit-tabs" role="tablist" aria-label={t.views}>
          {VIEWS.map(([id, label]) => (
            <button key={id} type="button" role="tab" aria-selected={view === id} onClick={() => setView(id)}>{label}</button>
          ))}
        </div>
        {notice && <p className="st-notice ds-banner" role="status">{notice}</p>}
        <div className={history.length ? "kit-split has-file" : "kit-split"} role="tabpanel" aria-label={t.viewLibrary} hidden={view !== "library"}>
          <KitLibrary selectedPath={history[history.length - 1]} onOpen={(path, next) => { setHistory([path]); setRemote(next); }} onStats={setLibStat} />
          <KitReader key={rev} history={history} onHistory={(next) => { setHistory(next); if (next.length < history.length) setRemote(undefined); }} remote={remote} />
        </div>
        <div className="kit-scroll" role="tabpanel" aria-label={t.viewSync} hidden={view !== "sync"}>
          {st ? <KitSync st={st} rev={rev} libStat={libStat} /> : <p className="empty">{notice ? t.failed : t.loading}</p>}
        </div>
      </div>
    </div>
  );
}
