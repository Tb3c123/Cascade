import { useCallback, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { ApiError } from "../api/client";
import { useBusy } from "../shared/busy/useBusy";
import { IconRefresh, IconX } from "../shared/icons";
import { vi } from "../shared/vi";
import { ChangeList } from "./ChangeList";
import { KitLibrary } from "./KitLibrary";
import { commitKit, getKitStatus, inKit, type KitStatus, touched, updateKit } from "./api";
import { ProjectSync } from "./ProjectSync";
import { kitVi as t } from "./text";
import "../storage/storage.css";
import "./kit.css";

const errText = (e: unknown) => (e instanceof ApiError && e.message ? e.message : t.failed);

export function KitPage({ onClose, onOpenFile }: { onClose: () => void; onOpenFile: (path: string) => void }) {
  const [st, setSt] = useState<KitStatus | null>(null);
  const [blocker, setBlocker] = useState<string | null>(null);
  const [notice, setNotice] = useState("");
  const [message, setMessage] = useState("");
  const [rev, setRev] = useState(0);
  const [projStat, setProjStat] = useState({ total: 0, stale: 0 });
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

  const act = (key: string, job: () => Promise<string>) => () => void run(key, async () => {
    try { setNotice(await job()); } catch (e) { setNotice(errText(e)); }
    await load();
  });
  const pull = act("update", async () => {
    const r = await updateKit();
    setRev((n) => n + 1);
    if (!r.updated) return t.nothing;
    const synced = r.sync_error ? t.syncFailed(r.sync_error) : r.sync?.available ? t.synced(touched(r.sync)) : "";
    return `${t.updated(r.from, r.to, r.files)} ${synced}`.trim();
  });
  const push = act("commit", async () => {
    const r = await commitKit(message, !local);
    setMessage("");
    if (local) return t.committedLocal(r.commit, r.files);
    return r.push_error ? t.pushFailed(r.commit, r.push_error) : t.committed(r.commit, r.files);
  });

  const local = !!st && !st.remote;
  const mine = st?.local_changes.filter((c) => inKit(st.kit_prefix, c.path)) ?? [];
  const other = st?.local_changes.filter((c) => !inKit(st.kit_prefix, c.path)) ?? [];
  return createPortal(
    <div className="st-page" role="dialog" aria-modal="true" aria-label={t.title}>
      <div className="ds-wrap">
        <header className="st-head">
          <div className="ds-title">
            <h2>{t.title}</h2>
            {st && <span className="ds-pill">{t.branch(st.branch, st.head)}</span>}
          </div>
          <button type="button" className="btn icon ghost" aria-label={vi.quota.refresh} aria-busy={busy === "load"} disabled={!!busy} onClick={() => void run("load", load)}><IconRefresh /></button>
          <button type="button" className="btn icon ghost" aria-label={vi.app.close} onClick={onClose}><IconX /></button>
        </header>
        <p className="kit-dim">{t.intro}</p>
        {notice && <p className="st-notice ds-banner" role="status">{notice}</p>}
        {!st ? <p className="empty">{notice ? t.failed : t.loading}</p> : (
          <div className="kit-scroll">
            <div className="ds-kpis">
              <div className={`ds-kpi ${st.behind > 0 ? "is-warn" : "is-ok"}`}>
                <span>Git</span>
                <b>{st.behind > 0 ? `${st.behind} commit` : "Mới nhất"}</b>
                <small>{st.ahead > 0 ? t.ahead(st.ahead) : local ? "Repo cục bộ" : "Đã đồng bộ"}</small>
              </div>
              <div className={`ds-kpi ${mine.length > 0 ? "is-warn" : ""}`}>
                <span>Sửa cục bộ</span>
                <b>{mine.length}</b>
                <small>{mine.length > 0 ? "Tệp trong kit đã sửa" : "Sạch sẽ"}</small>
              </div>
              <div className={`ds-kpi ${projStat.stale > 0 ? "is-warn" : "is-ok"}`}>
                <span>Dự án đồng bộ</span>
                <b>{projStat.total ? `${projStat.total - projStat.stale}/${projStat.total}` : "—"}</b>
                <small>{projStat.stale > 0 ? `${projStat.stale} dự án lệch` : "Đúng chuẩn kit"}</small>
              </div>
              <div className="ds-kpi is-acc">
                <span>Thư viện kit</span>
                <b>{libStat.agents + libStat.skills + libStat.rules}</b>
                <small>{libStat.agents}A · {libStat.skills}S · {libStat.rules}R</small>
              </div>
            </div>
            <div className="kit-grid">
              <div className="kit-col">
                <section className="ds-card">
                  <div className="ds-card-head"><h3>Nguồn Git</h3><span className={`ds-pill ${st.behind > 0 ? "is-warn" : "is-ok"}`}>{st.behind > 0 ? `${st.behind} cần kéo` : t.upToDate}</span></div>
                  <b className="kit-repo">{st.remote || st.repo_dir}</b>
                  <span className="kit-dim">{t.kit}: {st.kit_dir}</span>
                  {st.fetch_error && <span className="kit-warn">{t.fetchError(st.fetch_error)}</span>}
                  {local ? <span className="kit-dim">{t.noRemote}</span> : !st.upstream && <span className="kit-warn">{t.noUpstream}</span>}
                  {st.behind > 0 && (
                    <>
                      <h4 className="kit-sub">{t.behind(st.behind, st.incoming_files.length)}</h4>
                      <ul className="kit-files">{st.incoming_commits.map((c) => <li key={c}>{c}</li>)}</ul>
                      <ChangeList items={st.incoming_files} />
                      {blocker && <span className="kit-warn">{blocker}</span>}
                      <div className="kit-row">
                        <button type="button" className="btn primary" aria-busy={busy === "update"} disabled={!!busy || !!blocker} onClick={pull}>{t.update}</button>
                      </div>
                    </>
                  )}
                </section>
                {mine.length > 0 && (
                  <section className="ds-card" aria-label={t.commit}>
                    <div className="ds-card-head"><h3>{t.localKit(mine.length)}</h3></div>
                    <ChangeList items={mine} />
                    <div className="kit-row">
                      <input value={message} placeholder={t.message} aria-label={t.message} maxLength={200} onChange={(e) => setMessage(e.target.value)} />
                      <button type="button" className="btn primary" aria-busy={busy === "commit"} disabled={!!busy || !message.trim() || st.behind > 0} onClick={push}>{local ? t.commitLocal : t.commit}</button>
                    </div>
                    {st.behind > 0 && <span className="kit-dim">{t.pullFirst}</span>}
                  </section>
                )}
                <ProjectSync rev={rev} onStats={setProjStat} />
                {other.length > 0 && (
                  <section className="ds-card">
                    <h3 className="kit-dim">{t.localOther(other.length)}</h3>
                    <ChangeList items={other} />
                  </section>
                )}
              </div>
              <div className="kit-col">
                <KitLibrary onOpen={(path) => { onOpenFile(path); onClose(); }} onStats={setLibStat} />
              </div>
            </div>
          </div>
        )}
      </div>
    </div>,
    document.body,
  );
}
