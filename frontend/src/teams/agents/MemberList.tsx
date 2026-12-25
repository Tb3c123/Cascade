import { roomApi } from "../../api/roomIssues";
import type { RoomMember, RoomSnapshot, RoomWsEvent } from "../../api/rooms";
import type { RoomEntry } from "../TeamsView";
import { useAction } from "../useAction";

/** Máy chạy / thành viên đang nối; chỉ Host được thu hồi quyền. */
export function MemberList({ room, snap, apply }: { room: RoomEntry; snap: RoomSnapshot; apply: (ev: RoomWsEvent) => void }) {
  const { busy, error, run } = useAction();
  const online = new Set(snap.online_member_ids);
  const revoke = (m: RoomMember) => {
    if (!window.confirm(`Thu hồi quyền của “${m.display_name}” (${m.device_label})? Máy đó sẽ bị ngắt.`)) return;
    void run(async () => { await roomApi.revokeMember(room, m.id); apply({ type: "member_revoked", member_id: m.id }); });
  };
  return (
    <section className="tm-block" aria-label="Máy chạy và thành viên">
      <h3 className="tm-grp">Máy chạy / Thành viên</h3>
      {error && <p role="alert" className="tm-error">{error}</p>}
      <ul className="tm-members">
        {snap.members.map((m) => (
          <li key={m.id}>
            <span className={`tm-dot${online.has(m.id) ? " on" : ""}`} aria-hidden="true" />
            <span className="tm-grow">{m.display_name}{m.role === "host" && " (Host)"}<small>{m.device_label} · {online.has(m.id) ? "Trực tuyến" : "Ngoại tuyến"}</small></span>
            {!room.joinedId && m.role !== "host" && <button type="button" className="btn ghost tm-danger" disabled={busy} onClick={() => revoke(m)}>Thu hồi</button>}
          </li>
        ))}
      </ul>
    </section>
  );
}
