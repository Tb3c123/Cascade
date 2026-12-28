import { type FormEvent, useState } from "react";
import { setRoomGroup } from "../api/roomProjects";
import type { RoomEntry } from "./TeamsView";
import { useAction } from "./useAction";

interface Props {
  room: RoomEntry;
  currentLabel: string;
  onSaved: () => void;
}

/** Gán/đổi nhãn nhóm phòng cục bộ trên máy này (không gửi về Host). */
export function RoomGroupInput({ room, currentLabel, onSaved }: Props) {
  const [value, setValue] = useState(currentLabel);
  const { busy, error, run } = useAction();

  const submit = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      await setRoomGroup({
        joined_room_id: room.joinedId,
        room_id: room.joinedId ? undefined : room.roomId,
        group_label: value.trim(),
      });
      onSaved();
    });
  };

  return (
    <form className="tm-row" onSubmit={submit} aria-label="Nhãn nhóm phòng">
      <input
        value={value}
        maxLength={60}
        placeholder="Nhóm phòng (cục bộ)"
        aria-label="Nhãn nhóm phòng cục bộ"
        onChange={(e) => setValue(e.target.value)}
      />
      <button type="submit" className="btn ghost" disabled={busy || value.trim() === currentLabel}>Lưu</button>
      {error && <span role="alert" className="tm-error">{error}</span>}
    </form>
  );
}
