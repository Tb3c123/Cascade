import type { ReactNode } from "react";
import { IconSettings } from "../shared/icons";
import type { AppView } from "../useKanboardRunner";

interface Props {
  view: AppView;
  onChat: () => void;
  onKanboard: () => void;
  onTeams: () => void;
  onSchedules: () => void;
  onSettings: () => void;
  /** Số thông báo chưa đọc; chỉ hiện khi chuông đang bị che. */
  unread?: number;
}

const icon = (children: ReactNode) => (
  <svg className="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" focusable="false">{children}</svg>
);
const CHAT = icon(<path d="M5 5h14a1.5 1.5 0 0 1 1.5 1.5v9A1.5 1.5 0 0 1 19 17h-8l-5 3.5V17H5a1.5 1.5 0 0 1-1.5-1.5v-9A1.5 1.5 0 0 1 5 5z" />);
const BOARD = icon(<><rect x="4" y="4" width="4.5" height="16" rx="1" /><rect x="9.75" y="4" width="4.5" height="10" rx="1" /><rect x="15.5" y="4" width="4.5" height="13" rx="1" /></>);
const TEAMS = icon(<><circle cx="9" cy="8.5" r="3" /><path d="M3.5 19a5.5 5.5 0 0 1 11 0M15.5 6a3 3 0 0 1 0 5.5M17 14.5a5 5 0 0 1 3.5 4.5" /></>);
const SCHEDULES = icon(<><rect x="3.5" y="5" width="17" height="16" rx="2" /><path d="M7.5 3v4M16.5 3v4M3.5 10h17M8 14h.01M12 14h.01M16 14h.01M8 17h.01M12 17h.01" /></>);

function Item({ label, on, pressed, onClick, className, children, count = 0 }: { count?: number; label: string; on?: boolean; pressed?: boolean; onClick: () => void; className?: string; children: ReactNode }) {
  return (
    <button type="button" className={`rail-btn${className ? ` ${className}` : ""}`} title={label} aria-label={count ? `${label}, ${count} thông báo chưa đọc` : label}
      aria-current={on ? "page" : undefined} aria-pressed={pressed} onClick={onClick}>
      {children}<span className="rail-label">{label}</span>
      {count > 0 && <span className="rail-dot" aria-hidden="true">{count > 99 ? "99+" : count}</span>}
    </button>
  );
}

export function AppRail(p: Props) {
  return (
    <nav className="app-rail" aria-label="Điều hướng chính">
      <Item label="Hội thoại" count={p.view !== "chat" && p.view !== "schedules" ? p.unread : 0} on={p.view === "chat"} onClick={p.onChat}>{CHAT}</Item>
      <Item label="Bảng việc" on={p.view === "kanboard"} onClick={p.onKanboard}>{BOARD}</Item>
      <Item label="Teams" on={p.view === "teams"} onClick={p.onTeams}>{TEAMS}</Item>
      <Item label="Lên kế hoạch" on={p.view === "schedules"} onClick={p.onSchedules}>{SCHEDULES}</Item>
      <Item label="Cài đặt" on={p.view === "admin"} className="rail-end" onClick={p.onSettings}><IconSettings /></Item>
    </nav>
  );
}
