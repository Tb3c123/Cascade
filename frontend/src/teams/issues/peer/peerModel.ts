// Hàm thuần cho hộp duyệt nhận việc Peer: lọc theo phòng, rút mã băm, cộng badge.
import type { InboxItem } from "../../../api/roomIssues";
import type { PeerInboxItem } from "../../../api/peerInbox";

export const pendingPeer = (items: PeerInboxItem[]) => items.filter((i) => i.status === "pending");

/** Đang ở phòng đã tham gia thì chỉ lấy việc của phòng đó; phòng Host thấy tất cả (kèm tên phòng). */
export const peerForRoom = (items: PeerInboxItem[], joinedRoomId?: string) =>
  joinedRoomId ? items.filter((i) => i.joined_room_id === joinedRoomId) : items;

export const shortHash = (hash: string) => hash.slice(0, 12);

/** Việc trong phòng cộng việc chờ duyệt; lượt đã nằm trong danh sách duyệt không đếm hai lần. */
export function inboxBadge(items: InboxItem[], peer: PeerInboxItem[]): number {
  const pending = pendingPeer(peer);
  const ids = new Set(pending.map((p) => p.run_id));
  return items.filter((i) => !(i.kind === "run_queued" && ids.has(i.run_id ?? ""))).length + pending.length;
}
