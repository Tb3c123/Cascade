import { useCallback, useEffect, useState } from "react";
import { type JoinedRoom, type RoomTarget, type TeamRoom, deleteJoined, deleteRoom, errorText, listRooms } from "../api/rooms";
import type { WorkspaceInfo } from "../api/types";
import { IconX } from "../shared/icons";
import { CreateRoomModal } from "./CreateRoomModal";
import { JoinRoomModal } from "./JoinRoomModal";
import { RoomPanel } from "./RoomPanel";
import "./teams.css";
import "./teamsChat.css";

export interface RoomEntry extends RoomTarget { key: string; name: string; joinedId?: string }

const hosted = (r: TeamRoom): RoomEntry => ({ key: `h:${r.id}`, name: r.name, roomId: r.id, hostUrl: "", token: "" });
const joined = (j: JoinedRoom): RoomEntry => ({ key: `j:${j.id}`, name: j.room_name, roomId: j.room_id, hostUrl: j.host_url, token: j.peer_token, joinedId: j.id });

export function TeamsView({ workspaces, onClose }: { workspaces: WorkspaceInfo[]; onClose: () => void }) {
  const [rooms, setRooms] = useState<RoomEntry[] | null>(null);
  const [selected, setSelected] = useState("");
  const [modal, setModal] = useState<"create" | "join" | null>(null);
  const [error, setError] = useState("");
  const closeModal = useCallback(() => setModal(null), []);

  const reload = useCallback(async (select?: string) => {
    try {
      const data = await listRooms();
      setRooms([...data.hosted.map(hosted), ...data.joined.map(joined)]);
      if (select) setSelected(select);
      setError("");
    } catch (e) {
      setError(errorText(e));
    }
  }, []);
  useEffect(() => { void reload(); }, [reload]);

  const current = rooms?.find((r) => r.key === selected) ?? rooms?.[0];
  const remove = async (room: RoomEntry) => {
    const ask = room.joinedId ? `Rời phòng “${room.name}” trên máy này?` : `Xóa phòng “${room.name}”? Tin nhắn và việc chung sẽ mất, mọi máy bị ngắt.`;
    if (!window.confirm(ask)) return;
    try {
      await (room.joinedId ? deleteJoined(room.joinedId) : deleteRoom(room.roomId));
      setSelected("");
      await reload();
    } catch (e) {
      setError(errorText(e));
    }
  };

  const picker = (
    <div className="tm-rooms">
      <div className="tm-actions">
        <button type="button" className="btn primary" onClick={() => setModal("create")}>+ Tạo Room</button>
        <button type="button" className="btn tm-outline" onClick={() => setModal("join")}>Tham gia Room</button>
      </div>
      {(["Host", "Đã tham gia"] as const).map((group) => {
        const items = rooms?.filter((r) => !!r.joinedId === (group !== "Host")) ?? [];
        return items.length > 0 && (
          <div key={group} className="tm-list">
            <h2 className="tm-grp">{group}</h2>
            {items.map((r) => (
              <button type="button" key={r.key} className="tm-item" aria-current={r.key === current?.key || undefined} onClick={() => setSelected(r.key)}>{r.name}</button>
            ))}
          </div>
        );
      })}
    </div>
  );

  return (
    <section className="tmv" aria-label="Teams Room">
      <header className="tm-head">
        <h1>Teams Room</h1>
        <span className="tm-muted">CLI và quota chạy trên máy của từng người</span>
        <button type="button" className="btn icon ghost tm-end" aria-label="Đóng Teams Room" onClick={onClose}><IconX /></button>
      </header>
      {error && <p role="alert" className="tm-error">{error}</p>}
      {current ? <RoomPanel key={current.key} room={current} picker={picker} onRemove={() => void remove(current)} /> : (
        <div className="tm-empty">
          {rooms ? <p role="status">Chưa có phòng nào. Tạo phòng để làm Host, hoặc tham gia bằng địa chỉ và mã mời.</p> : !error && <p role="status">Đang tải danh sách phòng…</p>}
          {picker}
        </div>
      )}
      {modal === "create" && <CreateRoomModal workspaces={workspaces} onClose={closeModal} onDone={(id) => { closeModal(); void reload(`h:${id}`); }} />}
      {modal === "join" && <JoinRoomModal workspaces={workspaces} onClose={closeModal} onDone={(id) => { closeModal(); void reload(`j:${id}`); }} />}
    </section>
  );
}
