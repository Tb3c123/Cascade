import { type ReactNode, useCallback, useEffect, useState } from "react";
import { type LocalProject, type RoomGroup, groupLabelOf } from "../api/roomProjects";
import { type JoinedRoom, type RoomTarget, type TeamRoom, deleteJoined, deleteRoom, errorText, listRooms } from "../api/rooms";
import type { WorkspaceInfo } from "../api/types";
import type { Viewing } from "../notifications/notificationModel";
import { IconX } from "../shared/icons";
import type { RoomRequest } from "../useRoomNav";
import { CreateRoomModal } from "./CreateRoomModal";
import { JoinRoomModal } from "./JoinRoomModal";
import { RoomPanel } from "./RoomPanel";
import { ProjectActionsContext } from "./projectActions";
import { useRoomRequest } from "./useRoomRequest";
import "./teams.css";
import "./teamsChannels.css";
import "./teamsChat.css";
import "./teamsClone.css";
import "./teamsCompose.css";
import "./teamsIssues.css";
import "./teamsNodes.css";
import "./teamsPing.css";
import "./ai/ai.css";
import "./teamsTabs.css";

export interface RoomEntry extends RoomTarget { key: string; name: string; joinedId?: string; memberId?: string; localWorkspaceId?: string | null }

const hosted = (r: TeamRoom): RoomEntry => ({ key: `h:${r.id}`, name: r.name, roomId: r.id, hostUrl: "", token: "", localWorkspaceId: r.workspace_id });
const joined = (j: JoinedRoom): RoomEntry => ({ key: `j:${j.id}`, name: j.room_name, roomId: j.room_id, hostUrl: j.host_url, token: j.peer_token, joinedId: j.id, memberId: j.member_id, localWorkspaceId: j.local_workspace_id });

interface Props {
  workspaces: WorkspaceInfo[]; request?: RoomRequest | null; onClose: () => void; onOpenThread: (id: string) => void;
  /** Chuông thông báo (Topbar bị che khi mở Teams) và nơi báo kênh đang xem. */
  bell: ReactNode; onView: (room: Viewing["room"]) => void;
  /** Tải lại danh sách Dự án; có id thì mở luôn Dự án đó. */
  onOpenWorkspace: (id?: string, plan?: boolean) => void;
}

export function TeamsView({ workspaces, request, onClose, onOpenThread, bell, onView, onOpenWorkspace }: Props) {
  const [rooms, setRooms] = useState<RoomEntry[] | null>(null);
  const [groups, setGroups] = useState<RoomGroup[]>([]);
  const [localProjects, setLocalProjects] = useState<LocalProject[]>([]);
  const [selected, setSelected] = useState("");
  const [modal, setModal] = useState<"create" | "join" | null>(null);
  const [preset, setPreset] = useState<{ workspaceId: string; nonce: number } | null>(null);
  const [error, setError] = useState("");
  const [sideOpen, setSideOpen] = useState(false);
  const closeModal = useCallback(() => setModal(null), []);

  const reload = useCallback(async (select?: string) => {
    try {
      const data = await listRooms();
      setRooms([...data.hosted.map(hosted), ...data.joined.map(joined)]);
      setGroups(data.groups ?? []);
      setLocalProjects(data.local_projects ?? []);
      if (select) { setSelected(select); setSideOpen(false); }
      setError("");
    } catch (e) {
      setError(errorText(e));
    }
  }, []);
  useEffect(() => { void reload(); }, [reload]);
  const { focus, clear } = useRoomRequest(rooms, request, {
    select: (key) => { setSelected(key); setSideOpen(false); },
    create: (next) => { setSideOpen(false); setPreset(next); setModal(next ? "create" : null); },
    missing: () => setError("Phòng trong thông báo không còn trên máy này."),
  });

  const current = rooms?.find((r) => r.key === selected) ?? rooms?.[0];
  const remove = async (room: RoomEntry) => {
    const ask = room.joinedId ? `Rời phòng “${room.name}” trên máy này?` : `Xóa phòng “${room.name}”? Tin nhắn và Issue sẽ mất, mọi máy bị ngắt.`;
    if (!window.confirm(ask)) return;
    try {
      await (room.joinedId ? deleteJoined(room.joinedId) : deleteRoom(room.roomId));
      setSelected("");
      setSideOpen(false);
      await reload();
    } catch (e) {
      setError(errorText(e));
    }
  };

  const buckets = new Map<string, { label: string; items: RoomEntry[] }>();
  for (const r of rooms ?? []) {
    const raw = groupLabelOf(groups, r.hostUrl, r.roomId).trim();
    const label = raw || (r.joinedId ? "Đã tham gia" : "Host");
    const key = label.toLocaleLowerCase("vi");
    const bucket = buckets.get(key) ?? { label, items: [] };
    bucket.items.push(r);
    buckets.set(key, bucket);
  }
  const picker = (
    <div className="tm-rooms">
      <div className="tm-actions">
        <button type="button" className="btn primary" onClick={() => { setPreset(null); setModal("create"); }}>+ Tạo Room</button>
        <button type="button" className="btn tm-outline" onClick={() => setModal("join")}>Tham gia Room</button>
      </div>
      {[...buckets.values()].map(({ label, items }) => (
        <div key={label} className="tm-list">
          <h2 className="tm-grp">{label}</h2>
          {items.map((r) => (
            <button type="button" key={r.key} className="tm-item" aria-current={r.key === current?.key || undefined} onClick={() => { clear(); setSelected(r.key); setSideOpen(false); }}>
              {r.name}
            </button>
          ))}
        </div>
      ))}
    </div>
  );

  const projectActions = { linked: () => { onOpenWorkspace(); void reload(); }, open: onOpenWorkspace };

  return (
    <ProjectActionsContext.Provider value={projectActions}>
    <section className="tmv" aria-label="Teams Room">
      <header className="tm-head">
        <h1>Teams Room</h1>
        <span className="tm-muted">CLI và quota chạy trên máy của từng người</span>
        {current && (
          <button type="button" className="btn tm-outline tm-roompick" aria-expanded={sideOpen} aria-controls="tm-side" onClick={() => setSideOpen(!sideOpen)}>
            <span>{current.name}</span><span aria-hidden="true">▾</span>
          </button>
        )}
        {bell}
        <button type="button" className="btn icon ghost tm-end" aria-label="Đóng Teams Room" onClick={onClose}><IconX /></button>
      </header>
      {error && <p role="alert" className="tm-error">{error}</p>}
      {current ? <RoomPanel key={current.key} room={current} workspaces={workspaces} localProjects={localProjects} groupLabel={groupLabelOf(groups, current.hostUrl, current.roomId)} onLocalChange={() => void reload()} picker={picker} sideOpen={sideOpen} onRemove={() => void remove(current)} onOpenThread={onOpenThread} focus={focus?.key === current.key ? focus : null} onView={onView} /> : (
        <div className="tm-empty">
          {rooms ? <p role="status">Chưa có phòng nào. Tạo phòng để làm Host, hoặc tham gia bằng địa chỉ và mã mời.</p> : !error && <p role="status">Đang tải danh sách phòng…</p>}
          {picker}
        </div>
      )}
      {modal === "create" && <CreateRoomModal key={preset?.nonce} workspaces={workspaces} initialWorkspaceId={preset?.workspaceId} onClose={closeModal} onDone={(id) => { closeModal(); void reload(`h:${id}`); }} />}
      {modal === "join" && <JoinRoomModal workspaces={workspaces} onClose={closeModal} onDone={(id) => { closeModal(); void reload(`j:${id}`); }} />}
    </section>
    </ProjectActionsContext.Provider>
  );
}
