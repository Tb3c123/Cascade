import { useEffect, useRef } from "react";
import type { CliName, CliQuotaView } from "../api";
import { IconRefresh, IconX } from "../shared/icons";
import { TerminalPanel } from "../terminal/TerminalPanel";
import { useTerminal } from "../terminal/store";
import type { useCliUpdates } from "../updates/useCliUpdates";
import { CliCard } from "./CliCard";
import { authVi as t } from "./text";
import type { useCliAuth } from "./useCliAuth";
import "./cliauth.css";

const CLIS: CliName[] = ["agy", "claude", "codex"];

export interface CliBoxProps {
  focus: CliName;
  quotas: CliQuotaView[];
  auth: ReturnType<typeof useCliAuth>;
  updates: ReturnType<typeof useCliUpdates>;
  onRefreshQuota: () => Promise<void>;
  onClose: () => void;
}

/** Một hộp cho cả 3 CLI: đăng nhập, hạn mức, phiên bản. */
export function CliBox(p: CliBoxProps) {
  const ref = useRef<HTMLDivElement>(null);
  const term = useTerminal();
  const { onClose } = p;
  useEffect(() => {
    const away = (e: MouseEvent) => {
      const el = e.target as Element;
      if (!ref.current?.contains(el) && !el.closest(".q-chip, .tm-window")) onClose();
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [onClose]);

  const ok = p.auth.items.filter((a) => a.logged_in).length;
  const fresh = p.updates.items.filter((u) => u.update_available).length;
  const recheck = () => { void p.auth.refresh(); void p.onRefreshQuota(); };
  return (
    <div className="cli-box" ref={ref} role="dialog" aria-label={t.title}>
      <div className="cb-head">
        <h2>{t.title}</h2>
        <span className="cb-sum">{p.auth.error ? t.failedLoad : t.summary(ok, CLIS.length, fresh)}</span>
        <button type="button" className="btn ghost" aria-busy={p.auth.busy} disabled={p.auth.busy} onClick={recheck}><IconRefresh />{t.recheck}</button>
        <button type="button" className="btn icon ghost" aria-label={t.close} onClick={onClose}><IconX /></button>
      </div>
      <div className="cb-grid">
        {CLIS.map((cli) => (
          <CliCard key={cli} cli={cli} focused={cli === p.focus} quota={p.quotas.find((q) => q.cli === cli)}
            auth={p.auth.items.find((a) => a.cli === cli)} update={p.updates.items.find((u) => u.cli === cli)}
            job={p.updates.jobs[cli]} onAct={(action) => p.updates.act(cli, action)} onAuthChanged={p.auth.refresh} term={term} />
        ))}
      </div>
      <TerminalPanel term={term} />
      <p className="cb-dim">{t.tos}</p>
    </div>
  );
}
