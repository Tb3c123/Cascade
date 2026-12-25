import { type ReactNode, useState } from "react";
import type { RoomEntry } from "./TeamsView";

export const SECTIONS = [["inbox", "Inbox"], ["issues", "Issues"], ["agents", "Agents & Máy chạy"], ["general", "Chung"]] as const;
export type Section = (typeof SECTIONS)[number][0];

interface Props {
  room: RoomEntry; picker: ReactNode; status: string; section: Section; inbox: number;
  onSection: (s: Section) => void; onRemove: () => void;
}

/** Chọn phòng và 4 phân khu; trên điện thoại danh sách phòng thu gọn sau nút "Phòng". */
export function RoomSidebar({ room, picker, status, section, inbox, onSection, onRemove }: Props) {
  const [open, setOpen] = useState(false);
  return (
    <aside className="tm-side" data-open={open || undefined}>
      <button type="button" className="btn tm-outline tm-toggle" aria-expanded={open} onClick={() => setOpen(!open)}>Phòng: {room.name}</button>
      <div className="tm-side-rooms">
        {picker}
        <p className="tm-muted">ID: <code>{room.roomId}</code> · {status}</p>
        <button type="button" className="btn ghost tm-danger" onClick={onRemove}>{room.joinedId ? "Rời phòng" : "Xóa phòng"}</button>
      </div>
      <nav className="tm-nav" aria-label="Khu vực trong phòng">
        {SECTIONS.map(([id, label]) => (
          <button type="button" key={id} className="tm-item" aria-current={section === id || undefined} onClick={() => { setOpen(false); onSection(id); }}>
            {label}
            {id === "inbox" && inbox > 0 && <span className="tm-badge">{inbox}</span>}
          </button>
        ))}
      </nav>
    </aside>
  );
}
