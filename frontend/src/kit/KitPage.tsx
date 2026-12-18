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
  const [busy, run] = useBusy();

  const load = useCallback(async () => {
    try {
      const r = await getKitStatus(true);
      setSt(r.status);
      setBlocker(r.update_blocker);
    } catch (e) {
      setNotice(errText(e));
    }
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
      <header className="st-head">
        <h2>{t.title}</h2>
        <button type="button" className="btn icon ghost" aria-label={vi.quota.refresh} aria-busy={busy === "load"} disabled={!!busy} onClick={() => void run("load", load)}><IconRefresh /></button>
        <button type="button" className="btn icon ghost" aria-label={vi.app.close} onClick={onClose}><IconX /></button>
      </header>
      <div className="kit-body">
        <p className="kit-dim">{t.intro}</p>
        {notice && <p className="st-notice" role="status">{notice}</p>}
        {!st ? <p className="empty">{notice ? t.failed : t.loading}</p> : (
          <>
            <section>
              <b>{st.remote || st.repo_dir}</b>
              <span className="kit-dim">{t.branch(st.branch, st.head)} · {t.kit}: {st.kit_dir}</span>
              {st.fetch_error && <span className="kit-warn">{t.fetchError(st.fetch_error)}</span>}
              {local ? <span className="kit-dim">{t.noRemote}</span> : !st.upstream && <span className="kit-warn">{t.noUpstream}</span>}
              {st.ahead > 0 && <span>{t.ahead(st.ahead)}</span>}
            </section>
            <section aria-label={t.update}>
              {st.behind === 0 ? <span>{t.upToDate}</span> : (
                <>
                  <h3>{t.behind(st.behind, st.incoming_files.length)}</h3>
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
              <section aria-label={t.commit}>
                <h3>{t.localKit(mine.length)}</h3>
                <ChangeList items={mine} />
                <div className="kit-row">
                  <input value={message} placeholder={t.message} aria-label={t.message} maxLength={200} onChange={(e) => setMessage(e.target.value)} />
                  <button type="button" className="btn primary" aria-busy={busy === "commit"} disabled={!!busy || !message.trim() || st.behind > 0} onClick={push}>{local ? t.commitLocal : t.commit}</button>
                </div>
                {st.behind > 0 && <span className="kit-dim">{t.pullFirst}</span>}
              </section>
            )}
            <ProjectSync rev={rev} />
            <KitLibrary onOpen={(path) => { onOpenFile(path); onClose(); }} />
            {other.length > 0 && (
              <section>
                <h3 className="kit-dim">{t.localOther(other.length)}</h3>
                <ChangeList items={other} />
              </section>
            )}
          </>
        )}
      </div>
    </div>,
    document.body,
  );
}
