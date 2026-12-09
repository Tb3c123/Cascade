import { useEffect, useRef, useState } from "react";
import { logout, logoutAll } from "../api";
import { IconLogout, IconSettings } from "../shared/icons";
import { vi } from "../shared/vi";

export interface SidebarFooterProps {
  onOpenSettings: () => void;
  onLoggedOut: () => void;
}

const ITEM = { width: "100%", justifyContent: "flex-start" } as const;

export function SidebarFooter({ onOpenSettings, onLoggedOut }: SidebarFooterProps) {
  const [open, setOpen] = useState(false);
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

  const out = (fn: () => Promise<void>) => () => {
    setOpen(false);
    fn().then(onLoggedOut, onLoggedOut);
  };

  return (
    <div className="sb-foot" ref={ref} style={{ position: "relative" }}>
      <span className="avatar">{vi.auth.userName.charAt(0)}</span>
      <div className="who">{vi.auth.userName}</div>
      <div className="sidebar-foot-actions">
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
      {open && (
        <div
          className="popover"
          role="menu"
          style={{ top: "auto", bottom: "calc(100% + 4px)", right: 0, left: 0, width: "auto", padding: 6 }}
        >
          <button type="button" role="menuitem" className="btn ghost" style={ITEM} onClick={out(logout)}>
            {vi.auth.logout}
          </button>
          <button type="button" role="menuitem" className="btn ghost" style={ITEM} onClick={out(logoutAll)}>
            {vi.auth.logoutAll}
          </button>
        </div>
      )}
    </div>
  );
}
