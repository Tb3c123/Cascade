import { useEffect, useState } from "react";
import { ApiError } from "../api/client";
import { cancelCodexLogin, type CodexLoginView, getCodexLogin, startCodexLogin } from "./api";
import { CopyButton } from "./CopyButton";
import { authVi as t } from "./text";

const live = (v: CodexLoginView | null) => v?.state === "starting" || v?.state === "waiting";
const mmss = (secs: number) => `${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, "0")}`;

/** Đăng nhập codex bằng mã thiết bị: Cascade chỉ hiện URL của OpenAI và mã một lần. */
export function CodexLogin({ loggedIn, onChanged }: { loggedIn: boolean; onChanged: () => void }) {
  const [view, setView] = useState<CodexLoginView | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [error, setError] = useState("");
  const [now, setNow] = useState(() => Math.floor(Date.now() / 1000));

  useEffect(() => { getCodexLogin().then(setView, () => undefined); }, []);
  useEffect(() => {
    if (!live(view)) return;
    const timer = window.setInterval(() => {
      setNow(Math.floor(Date.now() / 1000));
      getCodexLogin().then((v) => { setView(v); if (!live(v)) onChanged(); }, () => undefined);
    }, 2000);
    return () => window.clearInterval(timer);
  }, [view, onChanged]);

  const start = async (confirm: boolean) => {
    setConfirming(false);
    setError("");
    try { setView(await startCodexLogin(confirm)); } catch (e) { setError(e instanceof ApiError && e.message ? e.message : t.failed); }
  };
  const cancel = async () => { setView(await cancelCodexLogin()); onChanged(); };

  if (view?.state === "waiting" && view.url && view.code) {
    const left = Math.max(0, (view.expires_at ?? now) - now);
    return (
      <div className="cb-flow" aria-live="polite">
        <span>{t.step1}</span>
        <code className="cb-cmd">{view.url}</code>
        <a className="ctl" href={view.url} target="_blank" rel="noopener noreferrer">{t.open}</a>
        <span>{t.step2(mmss(left))}</span>
        <div className="cb-code"><b className="num">{view.code}</b><CopyButton text={view.code} /></div>
        <button type="button" className="ctl ghost" onClick={() => void cancel()}>{t.cancel}</button>
      </div>
    );
  }
  return (
    <div className="cb-actions">
      {view?.state === "starting" && <span className="cb-dim">{t.starting}</span>}
      {view?.state === "done" && <span className="cb-ok">{t.done}</span>}
      {view?.state === "cancelled" && <span className="cb-dim">{t.cancelled}</span>}
      {view?.state === "failed" && <span className="cb-warn">{view.message || t.failed} {t.deviceHint}</span>}
      {error && <span className="cb-warn" role="alert">{error}</span>}
      {confirming ? (
        <>
          <span className="cb-warn">{t.confirmRelogin}</span>
          <button type="button" className="ctl upd-main" onClick={() => void start(true)}>{t.yes}</button>
          <button type="button" className="ctl" onClick={() => setConfirming(false)}>{t.no}</button>
        </>
      ) : (
        <button type="button" className={`ctl${loggedIn ? "" : " upd-main"}`} disabled={view?.state === "starting"}
          onClick={() => (loggedIn ? setConfirming(true) : void start(false))}>{loggedIn ? t.relogin : t.login}</button>
      )}
    </div>
  );
}
