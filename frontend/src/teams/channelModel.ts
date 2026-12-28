// Hàm thuần cho kênh chat trong Room: nhãn, kênh còn hiện, số `@ping` từng kênh.
import type { RoomChannelItem, RoomMessage } from "../api/rooms";

/** `ui-ux`, `#ui-ux`, `## ui-ux` → `# ui-ux`. */
export const channelLabel = (name: string) => `# ${name.trim().replace(/^(?:#\s*)+/, "")}`;

/** Kênh đầu tiên của phòng là kênh mặc định (không lưu trữ được). */
export const defaultChannelId = (channels: RoomChannelItem[]) => channels[0]?.id ?? "";

/** Ẩn kênh đã lưu trữ, trừ kênh được yêu cầu mở (`keep`) hoặc còn `@ping` chưa trả lời. */
export const visibleChannels = (channels: RoomChannelItem[], pings: RoomMessage[], keep = "") =>
  channels.filter((c) => !c.archived_at || c.id === keep || pings.some((p) => p.channel_id === c.id && p.ping_status !== "replied"));

/** Số `@ping` đang chờ của mỗi kênh. */
export function pingsByChannel(pings: RoomMessage[]): Record<string, number> {
  const count: Record<string, number> = {};
  for (const p of pings) count[p.channel_id] = (count[p.channel_id] ?? 0) + 1;
  return count;
}
