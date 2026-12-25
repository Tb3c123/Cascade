import { type FormEvent, type ReactNode, useState } from "react";
import { type RoomSnapshot, type RoomWsEvent, createChannel, errorText } from "../api/rooms";
import type { RoomEntry } from "./TeamsView";

interface Props {
  room: RoomEntry;
  picker: ReactNode;
  snap: RoomSnapshot | null;
  live: boolean;
  channelId?: string;
  onChannel: (id: string) => void;
  onRemove: () => void;
  apply: (ev: RoomWsEvent) => void;
}

export function RoomSidebar({ room, picker, snap, live, channelId, onChannel, onRemove, apply }: Props) {
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const add = async (e: FormEvent) => {
    e.preventDefault();
    if (!name.trim() || busy) return;
    setBusy(true);
    try {
      const channel = await createChannel(room, name.trim());
      apply({ type: "channel_created", channel });
      onChannel(channel.id);
      setName("");
      setError("");
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  };
  const online = new Set(snap?.online_member_ids);
  return (
    <aside className="tm-side">
      {picker}
      <p className="tm-muted">ID: <code>{room.roomId}</code> · {live ? `${online.size} máy đang nối` : "đang nối lại…"}</p>
      <h2 className="tm-grp">Kênh hội thoại</h2>
      <div className="tm-list">
        {snap?.channels.map((c) => (
          <button type="button" key={c.id} className="tm-item" aria-current={c.id === channelId || undefined} onClick={() => onChannel(c.id)}>
            {c.name.startsWith("#") ? c.name : `# ${c.name}`}
          </button>
        ))}
      </div>
      {snap && (
        <form className="tm-row" onSubmit={add}>
          <input aria-label="Tên kênh mới" placeholder="Kênh mới…" maxLength={80} value={name} onChange={(e) => setName(e.target.value)} />
          <button type="submit" className="btn tm-outline" aria-label="Thêm kênh" disabled={busy}>+</button>
        </form>
      )}
      {error && <p role="alert" className="tm-error">{error}</p>}
      <h2 className="tm-grp">Máy thành viên</h2>
      <ul className="tm-members">
        {snap?.members.map((m) => (
          <li key={m.id}>
            <span className={`tm-dot${online.has(m.id) ? " on" : ""}`} role="img" aria-label={online.has(m.id) ? "Trực tuyến" : "Ngoại tuyến"} />
            <span>{m.display_name}{m.role === "host" && " (Host)"}<small>{m.device_label}</small></span>
          </li>
        ))}
      </ul>
      <button type="button" className="btn ghost tm-leave" onClick={onRemove}>{room.joinedId ? "Rời phòng" : "Xóa phòng"}</button>
    </aside>
  );
}
