import { useEffect, useRef, useState } from "react";
import { logout, logoutAll } from "../api";
import { useBusy } from "../shared/busy/useBusy";
import { IconLogout, IconSettings } from "../shared/icons";
import { vi } from "../shared/vi";
import { StoragePage } from "../storage/StoragePage";
import { KitPage } from "../kit/KitPage";
import { kitVi } from "../kit/text";

export interface SidebarFooterProps {
  onOpenSettings: () => void;
  onOpenFile: (path: string) => void;
  onLoggedOut: () => void;
}

const ITEM = { width: "100%", justifyContent: "flex-start" } as const;
export function SidebarFooter({ onOpenSettings, onLoggedOut, onOpenFile }: SidebarFooterProps) {
  const [open, setOpen] = useState(false);
  const [storage, setStorage] = useState(false);
  const [kit, setKit] = useState(false);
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
      <span className="avatar">{vi.auth.userName.charAt(0)}</span>
      <div className="who">
        <span>{vi.auth.userName}</span>
      </div>
      <div className="sidebar-foot-actions">
        <button type="button" id="open-kit-btn" className="btn icon ghost" title={kitVi.open} aria-label={kitVi.open} onClick={() => setKit(true)}>
          <svg className="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} aria-hidden="true">
            <path d="M4 5.5A2.5 2.5 0 0 1 6.5 3H20v15H6.5A2.5 2.5 0 0 0 4 20.5zM4 20.5A2.5 2.5 0 0 0 6.5 23H20v-5M8 7h8M8 11h6" />
          </svg>
        </button>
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
      {kit && <KitPage onClose={() => setKit(false)} onOpenFile={onOpenFile} />}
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
