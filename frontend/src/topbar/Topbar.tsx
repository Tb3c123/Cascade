import { useCallback, useState } from "react";
import type { CliName, CliPref, CliQuotaView, ExecutionMode } from "../api";
import { IconAlert, IconBolt, IconEdit, IconLock, IconMenu, IconMoon, IconSun } from "../shared/icons";
import { formatModeTooltip, getMode } from "../shared/modeFlags";
import { vi } from "../shared/vi";
import { QuotaChip } from "./QuotaChip";
import { QuotaPopover } from "./QuotaPopover";

export interface TopbarProps {
  workspaceName: string;
  threadTitle: string;
  executionMode: ExecutionMode;
  activeCli: CliPref;
  quotas: CliQuotaView[];
  theme: "dark" | "light";
  menuOpen: boolean;
  sidebarCollapsed: boolean;
  overviewOpen: boolean;
  onToggleMenu: () => void;
  onToggleSidebar: () => void;
  onToggleOverview: () => void;
  onToggleTheme: () => void;
  onRefreshQuota: () => Promise<void>;
}

const MODE_ICONS = { lock: IconLock, edit: IconEdit, bolt: IconBolt, alert: IconAlert } as const;

export function Topbar(p: TopbarProps) {
  const [openCli, setOpenCli] = useState<CliName | null>(null);
  const close = useCallback(() => setOpenCli(null), []);
  const info = getMode(p.executionMode);
  const ModeIcon = MODE_ICONS[info.icon];
  const active = p.quotas.find((q) => q.cli === openCli);

  return (
    <header className="topbar">
      <button
        type="button"
        id="mobile-menu-btn"
        className="btn icon ghost"
        aria-label={p.menuOpen ? vi.sidebar.closeMenu : vi.sidebar.openMenu}
        aria-expanded={p.menuOpen}
        onClick={p.onToggleMenu}
      >
        <IconMenu />
      </button>
      <button
        type="button"
        id="sidebar-toggle"
        className="btn icon ghost"
        aria-label="Thu gọn hoặc mở Sidebar (Ctrl+B)"
        aria-pressed={!p.sidebarCollapsed}
        title="Thu gọn / mở Sidebar (Ctrl+B)"
        onClick={p.onToggleSidebar}
      >
        <svg className="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} aria-hidden="true">
          <rect x="3" y="4" width="18" height="16" rx="2" />
          <path d="M9 4v16" />
        </svg>
      </button>
      <div className="tb-title">
        <span className="crumb">{p.workspaceName} /</span>
        <h1>{p.threadTitle}</h1>
        <span
          id="ws-badge"
          className={`perm ${info.className}`}
          title={formatModeTooltip(p.executionMode, p.activeCli)}
        >
          <ModeIcon />
          {info.label}
        </span>
      </div>
      <div className="quota-bar" role="group" aria-label={vi.topbar.quota}>
        {p.quotas.map((q) => (
          <QuotaChip
            key={q.cli}
            quota={q}
            expanded={openCli === q.cli}
            onToggle={() => setOpenCli(openCli === q.cli ? null : q.cli)}
          />
        ))}
      </div>
      {active && <QuotaPopover quota={active} onClose={close} onRefreshQuota={p.onRefreshQuota} />}
      <button
        type="button"
        id="overview-toggle"
        className={`btn icon ghost${p.overviewOpen ? " active" : ""}`}
        aria-label="Mở Overview & Design"
        aria-pressed={p.overviewOpen}
        title="Overview & Design / Stitch"
        onClick={p.onToggleOverview}
      >
        <svg className="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} aria-hidden="true">
          <rect x="3" y="4" width="18" height="16" rx="2" />
          <path d="M15 4v16" />
        </svg>
      </button>
      <button
        type="button"
        id="theme-toggle"
        className="btn icon ghost"
        aria-label={vi.topbar.themeToggle}
        title={vi.topbar.themeToggle}
        onClick={p.onToggleTheme}
      >
        {p.theme === "dark" ? <IconSun /> : <IconMoon />}
      </button>
    </header>
  );
}
