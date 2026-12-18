import { useState } from "react";
import { closeTerminal, getTicket, saveTerminal } from "./api";
import { openTerminal, type TermState } from "./store";
import { errText, termVi as t } from "./text";
import { TotpPrompt } from "./TotpPrompt";

type Ask = "enable" | "shell" | "openShell";
const LABEL: Record<Ask, string> = { enable: t.totpEnable, shell: t.totpShell, openShell: t.totpOpen };

/** Cuối hộp Quản lý CLI: bật/tắt terminal web, Shell đầy đủ, phiên đang mở và nhật ký. */
export function TerminalPanel({ term }: { term: TermState }) {
  const [ask, setAsk] = useState<Ask | null>(null);
  const [error, setError] = useState("");
  const v = term.view;
  if (!v) return null;
  if (v.locked) return <section className="tm-panel"><b>{t.panel}</b><span className="cb-dim">{t.locked}</span></section>;

  const act = async (fn: () => Promise<unknown>) => {
    setError("");
    try { await fn(); } catch (e) { setError(errText(e)); }
  };
  const save = (enabled: boolean, full_shell = false) => act(async () => term.setView(await saveTerminal({ enabled, full_shell })));
  const submit = async (code: string) => {
    if (ask === "enable") term.setView(await saveTerminal({ enabled: true, totp: code }));
    if (ask === "shell") term.setView(await saveTerminal({ enabled: true, full_shell: true, totp: code }));
    if (ask === "openShell") openTerminal({ ticket: (await getTicket(code, "shell")).ticket, mode: "shell" });
    setAsk(null);
  };
  const status = !v.enabled ? t.off : v.full_shell ? t.onShell : t.onLogin;
  return (
    <section className="tm-panel" aria-label={t.panel}>
      <div className="tm-row">
        <b>{t.panel}</b>
        <span className={`cb-auth ${v.enabled ? "on" : "unk"}`}><i />{status}</span>
        {v.active && <span className="cb-dim">{t.active(v.active.mode, v.active.started_at)}</span>}
        <span className="tm-gap" />
        {v.active && <button type="button" className="ctl" onClick={() => act(async () => { await closeTerminal(); await term.reload(); })}>{t.closeSession}</button>}
        {v.full_shell && <button type="button" className="ctl" disabled={!!v.active} onClick={() => setAsk("openShell")}>{t.openShell}</button>}
        {v.full_shell && <button type="button" className="ctl ghost" onClick={() => save(true)}>{t.denyShell}</button>}
        {v.enabled && !v.full_shell && <button type="button" className="ctl ghost" onClick={() => setAsk("shell")}>{t.allowShell}</button>}
        {v.enabled
          ? <button type="button" className="ctl ghost" onClick={() => save(false)}>{t.disable}</button>
          : <button type="button" className="ctl" onClick={() => setAsk("enable")}>{t.enable}</button>}
      </div>
      <span className="cb-dim">{t.rules(v.idle_secs, v.max_secs)}</span>
      {ask && <TotpPrompt key={ask} label={LABEL[ask]} note={ask === "shell" ? t.shellWarn : undefined} onSubmit={submit} onCancel={() => setAsk(null)} />}
      {error && <span className="cb-warn" role="alert">{error}</span>}
      {v.audit.length > 0 && (
        <details className="cb-more">
          <summary>{t.audit}</summary>
          <ul className="tm-audit">{v.audit.map((a) => <li key={`${a.at}-${a.event}-${a.reason}`}>{t.auditLine(a)}</li>)}</ul>
        </details>
      )}
    </section>
  );
}
