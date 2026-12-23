import { useState } from "react";
import { ChangeList } from "./ChangeList";
import { inKit, type KitStatus } from "./api";
import { ProjectSync } from "./ProjectSync";
import { kitVi as t } from "./text";

/** Sub-tab đồng bộ: trạng thái Git, phần sửa cục bộ và luật trong các dự án. */
export function KitSync({ st, blocker, busy, rev, libStat, onPull, onCommit }: {
  st: KitStatus;
  blocker: string | null;
  busy: string | null;
  rev: number;
  libStat: { agents: number; skills: number; rules: number };
  onPull: () => void;
  onCommit: (message: string, done: () => void) => void;
}) {
  const [message, setMessage] = useState("");
  const [projStat, setProjStat] = useState({ total: 0, stale: 0 });
  const local = !st.remote;
  const mine = st.local_changes.filter((c) => inKit(st.kit_prefix, c.path));
  const other = st.local_changes.filter((c) => !inKit(st.kit_prefix, c.path));
  return (
    <>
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
                  <button type="button" className="btn primary" aria-busy={busy === "update"} disabled={!!busy || !!blocker} onClick={onPull}>{t.update}</button>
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
                <button type="button" className="btn primary" aria-busy={busy === "commit"} disabled={!!busy || !message.trim() || st.behind > 0} onClick={() => onCommit(message, () => setMessage(""))}>{local ? t.commitLocal : t.commit}</button>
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
      </div>
    </>
  );
}
