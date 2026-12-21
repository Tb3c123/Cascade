import { useCallback, useEffect, useState } from "react";
import { getStored } from "./alertStorage";

export function useIdeShortcuts(onCloseMenu: () => void, onToggleOverview: () => void) {
  const [sidebarCollapsed, setSidebarCollapsed] = useState(() => getStored("cascade_sb_collapsed") === "1");

  const toggleSidebar = useCallback(() => {
    setSidebarCollapsed((prev) => {
      const next = !prev;
      try {
        localStorage.setItem("cascade_sb_collapsed", next ? "1" : "0");
      } catch {
        /* Storage optional */
      }
      return next;
    });
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onCloseMenu();
        return;
      }
      if (!(e.metaKey || e.ctrlKey)) return;
      const k = e.key.toLowerCase();
      if (k === "b" && e.shiftKey) {
        e.preventDefault();
        onToggleOverview();
      } else if (k === "b") {
        e.preventDefault();
        toggleSidebar();
      } else if (k === "k") {
        e.preventDefault();
        setSidebarCollapsed(false);
        try {
          localStorage.setItem("cascade_sb_collapsed", "0");
        } catch {
          /* ignore */
        }
        window.setTimeout(() => document.getElementById("sidebar-search")?.focus(), 0);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onCloseMenu, onToggleOverview, toggleSidebar]);

  return { sidebarCollapsed, toggleSidebar };
}
