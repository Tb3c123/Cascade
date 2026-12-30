// Luật gộp các trang tin nhắn (hàm thuần).
import type { MessagePage } from "../api/messages";
import type { MessageRow, ThreadSegment } from "../api/types";
import { mergeSkillMaps, type SkillMap } from "../shared/messageSkills";
import { mergeSegments } from "./segmentModel";

export interface History {
  messages: MessageRow[];
  hasOlder: boolean;
  totalCount: number;
  segments?: ThreadSegment[];
  skillsByMsg?: SkillMap;
}

/** Chèn trang cũ hơn lên đầu; tin đã có (trùng `id`) giữ bản đang hiện. */
export function prependOlder(state: History, page: MessagePage): History {
  const known = new Set(state.messages.map((m) => m.id));
  const older = page.items.filter((m) => !known.has(m.id));
  return { messages: [...older, ...state.messages], hasOlder: page.has_older && older.length > 0, totalCount: page.total_count,
    segments: mergeSegments(state.segments, page.segments), skillsByMsg: mergeSkillMaps(state.skillsByMsg ?? {}, page.skills) };
}

/**
 * Nạp lại trang mới nhất mà không mất các trang cũ đã tải. Trang mới là bản đúng từ `seq` đầu của nó trở đi,
 * nên tin tạm còn mang id phía client cũng được thay bằng bản của máy chủ.
 */
export function mergeLatest(state: History, page: MessagePage): History {
  const first = page.items[0]?.seq;
  if (first === undefined) return { messages: [], hasOlder: false, totalCount: 0, segments: [] };
  const fresh = new Map(page.items.map((m) => [m.id, m]));
  const kept = state.messages.filter((m) => !fresh.has(m.id) && m.seq < first);
  return { messages: [...kept, ...page.items], hasOlder: kept.length ? state.hasOlder : page.has_older, totalCount: page.total_count,
    segments: mergeSegments(state.segments, page.segments), skillsByMsg: mergeSkillMaps(state.skillsByMsg ?? {}, page.skills) };
}
