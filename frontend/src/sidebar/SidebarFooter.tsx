import { Suspense, lazy, useEffect, useRef, useState } from "react";
import { logout, logoutAll } from "../api";
import { kitVi } from "../kit/text";
import { useBusy } from "../shared/busy/useBusy";
import { IconLogout, IconSettings } from "../shared/icons";
import { vi } from "../shared/vi";
const KitPage = lazy(() => import("../kit/KitPage").then((m) => ({ default: m.KitPage })));
const StoragePage = lazy(() => import("../storage/StoragePage").then((m) => ({ default: m.StoragePage })));

export interface SidebarFooterProps {
  onOpenSettings: () => void;
  onOpenFile: (path: string) => void;
  onLoggedOut: () => void;
}

const ITEM = { width: "100%", justifyContent: "flex-start", gap: 8 } as const;
const BookIcon = () => (
  <svg className="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} aria-hidden="true">
    <path d="M4 5.5A2.5 2.5 0 0 1 6.5 3H20v15H6.5A2.5 2.5 0 0 0 4 20.5zM4 20.5A2.5 2.5 0 0 0 6.5 23H20v-5M8 7h8M8 11h6" />
  </svg>
);
const DbIcon = () => (
  <svg className="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} aria-hidden="true">
    <ellipse cx="12" cy="6" rx="7" ry="3" />
    <path d="M5 6v12c0 1.7 3.1 3 7 3s7-1.3 7-3V6M5 12c0 1.7 3.1 3 7 3s7-1.3 7-3" />
  </svg>
);
const DotsIcon = () => (
  <svg className="i" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    <circle cx="5" cy="12" r="1.7" /><circle cx="12" cy="12" r="1.7" /><circle cx="19" cy="12" r="1.7" />
  </svg>
);

export function SidebarFooter({ onOpenSettings, onLoggedOut, onOpenFile }: SidebarFooterProps) {
  const [open, setOpen] = useState(false);
  const [storage, setStorage] = useState(false);
  const [kit, setKit] = useState(false);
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
  const act = (fn: () => void) => () => { setOpen(false); fn(); };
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
      <Suspense fallback={null}>{storage && <StoragePage onClose={() => setStorage(false)} />}</Suspense>
      <Suspense fallback={null}>{kit && <KitPage onClose={() => setKit(false)} onOpenFile={onOpenFile} />}</Suspense>
      {open && (
        <div className="popover sb-foot-popover" role="menu">
          <button type="button" id="open-kit-btn" role="menuitem" className="btn ghost" style={ITEM} onClick={act(() => setKit(true))}>
            <BookIcon />{kitVi.open}
          </button>
          <button type="button" id="open-storage-btn" role="menuitem" className="btn ghost" style={ITEM} onClick={act(() => setStorage(true))}>
            <DbIcon />{vi.storage.open}
          </button>
          <button type="button" id="open-settings-btn" role="menuitem" className="btn ghost" style={ITEM} onClick={act(onOpenSettings)}>
            <IconSettings />{vi.topbar.settings}
          </button>
          <hr className="sb-menu-sep" />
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
