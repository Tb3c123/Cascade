import { useCallback, useState } from "react";
import type { CliName, CliPref, CliQuotaView, ExecutionMode } from "../api";
import { IconAlert, IconBolt, IconEdit, IconLock, IconMenu, IconMoon, IconSun } from "../shared/icons";
import { formatModeTooltip, getMode } from "../shared/modeFlags";
import { vi } from "../shared/vi";
import { updatesVi } from "../updates/text";
import { useCliUpdates } from "../updates/useCliUpdates";
import { VersionSection } from "../updates/VersionSection";
import { BranchChip } from "./BranchChip";
import { QuotaChip } from "./QuotaChip";
import { QuotaPopover } from "./QuotaPopover";

export interface TopbarProps {
  workspaceName: string;
  workspaceId?: string | null;
  running: boolean;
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
  const updates = useCliUpdates();
  const info = getMode(p.executionMode);
  const ModeIcon = MODE_ICONS[info.icon];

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
        <BranchChip workspaceId={p.workspaceId} running={p.running} />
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
          <div className="q-slot" key={q.cli}>
            <QuotaChip
              quota={q}
              hasUpdate={updates.items.some((u) => u.cli === q.cli && u.update_available)}
              expanded={openCli === q.cli}
              onToggle={() => setOpenCli(openCli === q.cli ? null : q.cli)}
            />
            {openCli === q.cli && (
              <QuotaPopover quota={q} onClose={close} onRefreshQuota={p.onRefreshQuota}>
                <VersionSection key={q.cli} info={updates.items.find((u) => u.cli === q.cli)} job={updates.jobs[q.cli]} onAct={(action) => updates.act(q.cli, action)} />
              </QuotaPopover>
            )}
          </div>
        ))}
      </div>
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
      {updates.toast && (
        <div className="upd-toast" role="status">
          <span>{updatesVi.toast(updates.toast)}</span>
          <button type="button" className="btn ghost" onClick={updates.dismiss}>{updatesVi.dismiss}</button>
        </div>
      )}
    </header>
  );
}
