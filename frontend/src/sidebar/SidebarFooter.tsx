import { useEffect, useRef, useState } from "react";
import { logout, logoutAll } from "../api";
import { useBusy } from "../shared/busy/useBusy";
import { IconLogout } from "../shared/icons";
import { vi } from "../shared/vi";

export interface SidebarFooterProps {
  onLoggedOut: () => void;
}

const ITEM = { width: "100%", justifyContent: "flex-start", gap: 8 } as const;
const DotsIcon = () => (
  <svg className="i" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    <circle cx="5" cy="12" r="1.7" /><circle cx="12" cy="12" r="1.7" /><circle cx="19" cy="12" r="1.7" />
  </svg>
);

export function SidebarFooter({ onLoggedOut }: SidebarFooterProps) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => { if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [open]);

  const [leaving, run] = useBusy();
  const out = (key: string, fn: () => Promise<void>) => () => void run(key, () => fn().then(onLoggedOut, onLoggedOut));

  return (
    <div className="sb-foot" ref={ref} style={{ position: "relative" }}>
      <button
        type="button"
        id="owner-menu-btn"
        className="sb-foot-trigger"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={vi.auth.userName}
        onClick={() => setOpen((o) => !o)}
      >
        <span className="avatar">{vi.auth.userName.charAt(0)}</span>
        <span className="who"><span>{vi.auth.userName}</span></span>
        <span className="sb-foot-more"><DotsIcon /></span>
      </button>
      {open && (
        <div className="popover sb-foot-popover" role="menu">
          <button type="button" role="menuitem" className="btn ghost" style={ITEM} aria-busy={leaving === "one"} disabled={!!leaving} onClick={out("one", logout)}>
            <IconLogout />{vi.auth.logout}
          </button>
          <button type="button" role="menuitem" className="btn ghost" style={ITEM} aria-busy={leaving === "all"} disabled={!!leaving} onClick={out("all", logoutAll)}>
            <IconLogout />{vi.auth.logoutAll}
          </button>
        </div>
      )}
    </div>
  );
}
