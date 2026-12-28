import { type ReactNode, useState } from "react";
import { RoomGroupInput } from "./RoomGroupInput";
import type { RoomEntry } from "./TeamsView";

export const SECTIONS = [["general", "Chat chung"], ["issues", "Bảng việc"], ["nodes", "Máy & Git"]] as const;
export type Section = (typeof SECTIONS)[number][0];

interface Props {
  room: RoomEntry; picker: ReactNode; status: string; section: Section; badges: Partial<Record<Section, number>>;
  groupLabel: string; onLocalChange: () => void;
  onSection: (s: Section) => void; onRemove: () => void;
}

/** Chọn phòng và 3 mục; trên điện thoại danh sách phòng thu gọn sau nút "Phòng". */
export function RoomSidebar({ room, picker, status, section, badges, groupLabel, onLocalChange, onSection, onRemove }: Props) {
  const [open, setOpen] = useState(false);
  return (
    <aside className="tm-side" data-open={open || undefined}>
      <button type="button" className="btn tm-outline tm-toggle" aria-expanded={open} onClick={() => setOpen(!open)}>Phòng: {room.name}</button>
      <div className="tm-side-rooms">
        {picker}
        <RoomGroupInput key={`${room.key}:${groupLabel}`} room={room} currentLabel={groupLabel} onSaved={onLocalChange} />
        <p className="tm-muted">ID: <code>{room.roomId}</code> · {status}</p>
        <button type="button" className="btn ghost tm-danger" onClick={onRemove}>{room.joinedId ? "Rời phòng" : "Xóa phòng"}</button>
      </div>
      <nav className="tm-nav" aria-label="Khu vực trong phòng">
        {SECTIONS.map(([id, label]) => (
          <button type="button" key={id} className="tm-item" aria-current={section === id || undefined} onClick={() => { setOpen(false); onSection(id); }}>
            {label}
            {!!badges[id] && <span className="tm-badge">{badges[id]}</span>}
          </button>
        ))}
      </nav>
    </aside>
  );
}
