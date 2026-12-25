import type { RoomSnapshot, RoomWsEvent } from "../api/rooms";
import { GitTargetForm } from "./GitTargetForm";
import { InviteBar } from "./InviteBar";
import { MemberList } from "./MemberList";
import type { RoomEntry } from "./TeamsView";

/** Mục "Máy & Git": Git Target, máy đang nối và mã mời. */
export function RoomNodesPane({ room, snap, apply }: { room: RoomEntry; snap: RoomSnapshot; apply: (ev: RoomWsEvent) => void }) {
  const { git_repo_url, git_base_branch, git_push_mode } = snap.room;
  return (
    <div className="tm-fill">
      <div className="tm-top">
        <b>Máy &amp; Git</b>
        {!room.joinedId && <InviteBar room={snap.room} />}
      </div>
      <div className="tm-scroll">
        {/* Đổi cấu hình từ nơi khác thì dựng lại form theo giá trị mới. */}
        <GitTargetForm key={`${git_repo_url}|${git_base_branch}|${git_push_mode}`} target={room} room={snap.room} readOnly={!!room.joinedId} apply={apply} />
        <MemberList room={room} snap={snap} apply={apply} />
      </div>
    </div>
  );
}
