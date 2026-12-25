// Hàm thuần cho `@ping` đa máy, trích dẫn và lựa chọn chạy mặc định.
import type { RunChoice } from "../api/roomV2";
import type { PingStatus, RoomMember, RoomMessage } from "../api/rooms";

export const PING_LABEL: Record<Exclude<PingStatus, "">, string> = { sent: "Đã gửi", acked: "Đã nhận", working: "Đang làm", replied: "Đã trả lời" };
export const pingLabel = (status?: PingStatus) => (status ? PING_LABEL[status] : "");

export const memberLabel = (m: RoomMember) => `${m.display_name} · ${m.device_label}`;

/** Thành viên ứng với máy đang mở: phòng đã tham gia dùng `memberId`, phòng Host lấy vai `host`. */
export const selfMemberId = (members: RoomMember[], joinedMemberId?: string) =>
  joinedMemberId ?? members.find((m) => m.role === "host")?.id ?? "";

/** Từ khóa đang gõ sau `@` ở cuối đoạn trước con trỏ; `null` nếu không phải đang ping. */
export const mentionQuery = (before: string): string | null => /(?:^|\s)@([^@\s]*)$/.exec(before)?.[1] ?? null;

/** Thay `@từ-khóa` đang gõ (hoặc chèn mới tại con trỏ) bằng `@Tên `. */
export function insertMention(text: string, caret: number, name: string): string {
  const before = text.slice(0, caret);
  const query = mentionQuery(before);
  const head = query === null ? before.replace(/(\S)$/, "$1 ") : before.slice(0, before.length - query.length - 1);
  return `${head}@${name} ${text.slice(caret).replace(/^ /, "")}`;
}

/** Máy có thể ping: trừ máy mình, khớp tên hoặc thiết bị, máy đang trực tuyến đứng trước. */
export function suggestMachines(members: RoomMember[], online: string[], selfId: string, query: string): RoomMember[] {
  const needle = query.toLowerCase();
  const on = new Set(online);
  return members.filter((m) => m.id !== selfId && memberLabel(m).toLowerCase().includes(needle))
    .sort((a, b) => Number(on.has(b.id)) - Number(on.has(a.id)));
}

/** Tin ping máy này mà chưa được trả lời. */
export const pendingPings = (messages: RoomMessage[], selfId: string) =>
  messages.filter((m) => !!selfId && m.target_member_id === selfId && m.member_id !== selfId && m.ping_status !== "replied");

export const quoteText = (body: string, max = 80) => {
  const line = body.replace(/\s+/g, " ").trim();
  return line.length > max ? `${line.slice(0, max)}…` : line;
};

export const shortSha = (sha: string) => sha.slice(0, 7);

export const defaultChoice = (workspaceId?: string | null): RunChoice => ({ workspace_id: workspaceId ?? "", cli: "auto", execution_mode: "edit" });

export const claimable = (status: string) => status === "backlog" || status === "todo";
