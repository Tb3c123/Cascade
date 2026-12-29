import { roomApi } from "../api/roomIssues";
import type { RoomMember, RoomSnapshot, RoomWsEvent } from "../api/rooms";
import { aiPolicyLabel, composerMembers, memberStatus, presenceLabel } from "./ai/model";
import { InviteBar } from "./InviteBar";
import { memberLabel } from "./pingModel";
import type { RoomEntry } from "./TeamsView";
import { useAction } from "./useAction";

/** Máy Cascade đang nối vào phòng; chỉ Host được mời thêm và thu hồi quyền. */
export function MemberList({ room, snap, apply }: { room: RoomEntry; snap: RoomSnapshot; apply: (ev: RoomWsEvent) => void }) {
  const { busy, error, run } = useAction();
  const revoke = (m: RoomMember) => {
    if (!window.confirm(`Thu hồi quyền của “${m.display_name}” (${m.device_label})? Máy đó sẽ bị ngắt.`)) return;
    void run(async () => { await roomApi.revokeMember(room, m.id); apply({ type: "member_revoked", member_id: m.id }); });
  };
  return (
    <section className="tm-panel" aria-label="Máy Cascade đang nối">
      <div className="tm-sechead">
        <h3>Máy Cascade đang nối ({snap.members.length})</h3>
        {!room.joinedId && <InviteBar room={snap.room} />}
      </div>
      {error && <p role="alert" className="tm-error">{error}</p>}
      <ul className="tm-members">
        {composerMembers(snap).map((m) => (
          <li key={m.id}>
            <span className={`tm-dot ai-dot ${memberStatus(m, snap.online_member_ids)}`} aria-hidden="true" />
            <span className="tm-grow">{memberLabel(m)}{m.role === "host" && " (Host)"}<small>{presenceLabel(m, snap.online_member_ids)} · AI: {aiPolicyLabel(m)}</small></span>
            {!room.joinedId && m.role !== "host" && <button type="button" className="btn ghost tm-danger" disabled={busy} onClick={() => revoke(m)}>Thu hồi</button>}
          </li>
        ))}
      </ul>
    </section>
  );
}
