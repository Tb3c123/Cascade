import type { ReactNode } from "react";
import { IconSettings } from "../shared/icons";
import type { AppView } from "../useKanboardRunner";

interface Props {
  view: AppView;
  overviewOpen: boolean;
  onChat: () => void;
  onKanboard: () => void;
  onTeams: () => void;
  onToggleOverview: () => void;
  onSettings: () => void;
}

const icon = (children: ReactNode) => (
  <svg className="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" focusable="false">{children}</svg>
);
const CHAT = icon(<path d="M5 5h14a1.5 1.5 0 0 1 1.5 1.5v9A1.5 1.5 0 0 1 19 17h-8l-5 3.5V17H5a1.5 1.5 0 0 1-1.5-1.5v-9A1.5 1.5 0 0 1 5 5z" />);
const BOARD = icon(<><rect x="4" y="4" width="4.5" height="16" rx="1" /><rect x="9.75" y="4" width="4.5" height="10" rx="1" /><rect x="15.5" y="4" width="4.5" height="13" rx="1" /></>);
const PANEL = icon(<><rect x="4" y="5" width="16" height="14" rx="2" /><path d="M14 5v14" /></>);

const TEAMS = icon(<><circle cx="9" cy="8.5" r="3" /><path d="M3.5 19a5.5 5.5 0 0 1 11 0M15.5 6a3 3 0 0 1 0 5.5M17 14.5a5 5 0 0 1 3.5 4.5" /></>);

function Item({ label, on, pressed, onClick, className, children }: { label: string; on?: boolean; pressed?: boolean; onClick: () => void; className?: string; children: ReactNode }) {
  return (
    <button type="button" className={`rail-btn${className ? ` ${className}` : ""}`} title={label} aria-label={label}
      aria-current={on ? "page" : undefined} aria-pressed={pressed} onClick={onClick}>
      {children}<span className="rail-label">{label}</span>
    </button>
  );
}

export function AppRail(p: Props) {
  return (
    <nav className="app-rail" aria-label="Điều hướng chính">
      <Item label="Hội thoại" on={p.view === "chat"} onClick={p.onChat}>{CHAT}</Item>
      <Item label="Bảng việc" on={p.view === "kanboard"} onClick={p.onKanboard}>{BOARD}</Item>
      <Item label="Teams" on={p.view === "teams"} onClick={p.onTeams}>{TEAMS}</Item>
      <Item label="Tổng quan" pressed={p.view === "chat" && p.overviewOpen} onClick={p.onToggleOverview}>{PANEL}</Item>
      <Item label="Cài đặt" on={p.view === "admin"} className="rail-end" onClick={p.onSettings}><IconSettings /></Item>
    </nav>
  );
}
