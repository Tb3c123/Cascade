import type { ReactNode } from "react";
import { RoomGroupInput } from "./RoomGroupInput";
import type { RoomEntry } from "./TeamsView";

interface Props {
  room: RoomEntry; picker: ReactNode; status: string; open: boolean;
  groupLabel: string; onLocalChange: () => void; onRemove: () => void;
}

/** Sidebar chỉ để chọn phòng; trên điện thoại mở phủ kín từ nút tên phòng ở header. */
export function RoomSidebar({ room, picker, status, open, groupLabel, onLocalChange, onRemove }: Props) {
  return (
    <aside id="tm-side" className="tm-side" aria-label="Danh sách phòng" data-open={open || undefined}>
      {picker}
      <section className="tm-current" aria-label="Phòng đang chọn">
        <p className="tm-current-name">Phòng đang chọn: <b>{room.name}</b></p>
        <RoomGroupInput key={`${room.key}:${groupLabel}`} room={room} currentLabel={groupLabel} onSaved={onLocalChange} />
        <p className="tm-muted">ID: <code>{room.roomId}</code> · {status}</p>
        <button type="button" className="btn ghost tm-danger" onClick={onRemove}>{room.joinedId ? "Rời phòng" : "Xóa phòng"}</button>
      </section>
    </aside>
  );
}
