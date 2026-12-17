import { useEffect, useRef, useState } from "react";
import { logout, logoutAll } from "../api";
import { useBusy } from "../shared/busy/useBusy";
import { IconLogout, IconSettings } from "../shared/icons";
import { vi } from "../shared/vi";
import { StoragePage } from "../storage/StoragePage";

export interface SidebarFooterProps {
  onOpenSettings: () => void;
  onLoggedOut: () => void;
}

const DOCS_URL = "https://github.com/Tb3c123/Cascade/tree/main/docs";
const ITEM = { width: "100%", justifyContent: "flex-start" } as const;
const built = new Date(__BUILD_TIME__);
const two = (n: number) => String(n).padStart(2, "0");
const VERSION = `v${__APP_VERSION__} · ${two(built.getDate())}/${two(built.getMonth() + 1)} ${two(built.getHours())}:${two(built.getMinutes())}`;

export function SidebarFooter({ onOpenSettings, onLoggedOut }: SidebarFooterProps) {
  const [open, setOpen] = useState(false);
  const [storage, setStorage] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  const [leaving, run] = useBusy();
  const out = (key: string, fn: () => Promise<void>) => () =>
    void run(key, () => fn().then(onLoggedOut, onLoggedOut));

  return (
    <div className="sb-foot" ref={ref} style={{ position: "relative" }}>
      <a className="sb-docs" href={DOCS_URL} target="_blank" rel="noreferrer">
        <svg className="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} aria-hidden="true">
          <path d="M12 6.5C10 5 7 4.5 4 5v13c3-.5 6 0 8 1.5 2-1.5 5-2 8-1.5V5c-3-.5-6 0-8 1.5zM12 6.5v13" />
        </svg>
        {vi.sidebar.docs}
      </a>
      <span className="avatar">{vi.auth.userName.charAt(0)}</span>
      <div className="who">
        {vi.auth.userName}
        <small id="app-version" style={{ display: "block", color: "var(--text-3)", fontSize: "var(--fs-xs)" }}>{VERSION}</small>
      </div>
      <div className="sidebar-foot-actions">
        <button type="button" id="open-storage-btn" className="btn icon ghost" title={vi.storage.open} aria-label={vi.storage.open} onClick={() => setStorage(true)}>
          <svg className="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} aria-hidden="true">
            <ellipse cx="12" cy="6" rx="7" ry="3" />
            <path d="M5 6v12c0 1.7 3.1 3 7 3s7-1.3 7-3V6M5 12c0 1.7 3.1 3 7 3s7-1.3 7-3" />
          </svg>
        </button>
        <button
          type="button"
          id="open-settings-btn"
          className="btn icon ghost"
          title={vi.topbar.settings}
          aria-label={vi.topbar.settings}
          onClick={onOpenSettings}
        >
          <IconSettings />
        </button>
        <button
          type="button"
          className="btn icon ghost"
          aria-haspopup="menu"
          aria-expanded={open}
          aria-label={vi.auth.logout}
          onClick={() => setOpen((o) => !o)}
        >
          <IconLogout />
        </button>
      </div>
      {storage && <StoragePage onClose={() => setStorage(false)} />}
      {open && (
        <div
          className="popover"
          role="menu"
          style={{ top: "auto", bottom: "calc(100% + 4px)", right: 0, left: 0, width: "auto", padding: 6 }}
        >
          <button type="button" role="menuitem" className="btn ghost" style={ITEM} aria-busy={leaving === "one"} disabled={!!leaving} onClick={out("one", logout)}>
            {vi.auth.logout}
          </button>
          <button type="button" role="menuitem" className="btn ghost" style={ITEM} aria-busy={leaving === "all"} disabled={!!leaving} onClick={out("all", logoutAll)}>
            {vi.auth.logoutAll}
          </button>
        </div>
      )}
    </div>
  );
}
