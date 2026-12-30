import type { SkillMap } from "../shared/messageSkills";
import { apiFetch } from "./client";
import type { MessageRow, ThreadSegment } from "./types";

/** Số tin tải mỗi trang: trang đầu khi mở chat và mỗi lần tải tin cũ hơn. */
export const MESSAGE_PAGE = 40;

export interface MessagePage {
  items: MessageRow[];
  has_older: boolean;
  total_count: number;
  segments?: ThreadSegment[];
  skills?: SkillMap;
}

interface Res {
  messages?: MessageRow[];
  items?: MessageRow[];
  attachments?: Record<string, MessageRow["attachments"]>;
  has_older?: boolean;
  total_count?: number;
  segments?: ThreadSegment[];
  skills?: SkillMap;
}

/** Trang tin mới nhất, hoặc trang ngay trước `beforeSeq`. Gắn tệp đính kèm (theo số thứ tự tin) vào từng tin. */
export async function listMessages(id: string, beforeSeq?: number, limit = MESSAGE_PAGE): Promise<MessagePage> {
  const query = new URLSearchParams(beforeSeq === undefined ? {} : { before_seq: String(beforeSeq) });
  query.set("limit", String(limit));
  const res = await apiFetch<Res>(`/api/threads/${encodeURIComponent(id)}/messages?${query}`);
  const rows = res.messages ?? res.items ?? [];
  const items = rows.map((m) => ({ ...m, attachments: res.attachments?.[String(m.seq)] })).sort((a, b) => a.seq - b.seq);
  return { items, has_older: res.has_older === true, total_count: res.total_count ?? items.length, segments: res.segments ?? [], skills: res.skills ?? {} };
}
