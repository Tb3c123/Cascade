import type { KeyboardEvent } from "react";

const SECTIONS = [["general", "Chat chung", "Chat"], ["issues", "Bảng việc", "Việc"], ["nodes", "Máy & Git", "Máy & Git"]] as const;
export type Section = (typeof SECTIONS)[number][0];

interface Props {
  name: string; status: string; live: boolean; section: Section;
  badges: Partial<Record<Section, number>>; onSection: (s: Section) => void;
}

/** Thanh phòng: tên Room, trạng thái nối và 3 tab ngang (điện thoại chỉ còn 3 tab). */
export function RoomTabs({ name, status, live, section, badges, onSection }: Props) {
  // Mũi tên trái/phải chuyển tab theo mẫu ARIA tablist.
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const next = (SECTIONS.findIndex(([id]) => id === section) + step + SECTIONS.length) % SECTIONS.length;
    onSection(SECTIONS[next][0]);
    e.currentTarget.querySelectorAll<HTMLButtonElement>('[role="tab"]')[next]?.focus();
  };

  return (
    <div className="tm-roombar">
      <div className="tm-roomtitle">
        <b title={name}>{name}</b>
        <span className={`tm-dot${live ? " on" : ""}`} aria-hidden="true" />
        <span className="tm-muted" role="status">{status}</span>
      </div>
      <div className="tm-tabs" role="tablist" aria-label="Khu vực trong phòng" onKeyDown={onKey}>
        {SECTIONS.map(([id, label, short]) => (
          <button type="button" role="tab" key={id} id={`tm-tab-${id}`} className="tm-tab" aria-selected={section === id}
            aria-controls={section === id ? `tm-panel-${id}` : undefined} tabIndex={section === id ? 0 : -1} onClick={() => onSection(id)}>
            <span className="tm-long">{label}</span><span className="tm-short">{short}</span>
            {!!badges[id] && <span className="tm-badge">{badges[id]}</span>}
          </button>
        ))}
      </div>
    </div>
  );
}
