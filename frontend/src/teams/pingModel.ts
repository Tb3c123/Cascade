// Hàm thuần cho `@ping` đa máy, trích dẫn và lựa chọn chạy mặc định.
import type { RunChoice } from "../api/roomV2";
import type { RoomMember, RoomMessage, TargetKind } from "../api/rooms";
import { AI_STATE_LABEL, aiState, memberStatus } from "./ai/model";

export interface PingState { text: string; tone: "" | "wait" | "working" | "replied" | "stopped"; tip?: string }

/** Nhãn tin có đích: nhắn người, hoặc 1 trong 6 trạng thái AI. `aiReplied`: có tin rep `kind = "ai"`. */
export function pingState(m: RoomMessage, aiReplied: boolean, machine: string): PingState | null {
  const state = aiState(m);
  if (m.target_kind === "human" && state !== "working" && state !== "done") return { text: "Nhắn người", tone: "" };
  if (!state) return null;
  if (state === "working") return { text: `AI của ${machine} đang làm`, tone: "working" };
  if (state === "done") return { text: aiReplied ? `AI của ${machine} đã trả lời` : "Đã trả lời", tone: "replied" };
  if (state === "stopped") return { text: AI_STATE_LABEL.stopped, tone: "stopped" };
  const text = m.hold === "limit" ? "Chạm mốc phanh · chờ chủ máy" : AI_STATE_LABEL[state];
  return { text, tone: "wait", tip: m.ping_status === "sent" ? "Đã gửi" : "Máy đã nhận" };
}

/** ID các tin đã được AI trả lời. */
export const aiRepliedIds = (messages: RoomMessage[]) =>
  new Set(messages.filter((m) => m.kind === "ai" && m.reply_to_id).map((m) => m.reply_to_id));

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
  const on = (m: RoomMember) => Number(memberStatus(m, online) !== "offline");
  return members.filter((m) => m.id !== selfId && memberLabel(m).toLowerCase().includes(needle))
    .sort((a, b) => on(b) - on(a));
}

export interface MentionOption { member: RoomMember; kind: TargetKind }
/** Tên hiện sau `@`: giao AI làm thì thêm `(AI)`. */
export const mentionName = (name: string, kind: TargetKind) => (kind === "ai" ? `${name} (AI)` : name);
/** Mỗi máy hai lựa chọn; "Nhắn người" đứng trước để Enter không vô tình giao AI. */
export const mentionOptions = (machines: RoomMember[]): MentionOption[] =>
  machines.flatMap((member) => [{ member, kind: "human" as const }, { member, kind: "ai" as const }]);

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
