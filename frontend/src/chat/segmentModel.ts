// Luật ghép mốc chặng vào dòng tin (hàm thuần).
import type { MessageRow, ThreadSegment } from "../api/types";

export interface Divider {
  segment: ThreadSegment;
  /** Số thứ tự chặng, tính từ 1. */
  number: number;
  /** Lý do mở chặng kế tiếp, tức là vì sao phiên CLI được làm mới ở mốc này. */
  reason: string | null;
}

/** Gộp theo `id`, bản mới thay bản cũ, xếp theo `start_seq`. */
export function mergeSegments(old: ThreadSegment[] = [], next: ThreadSegment[] = []): ThreadSegment[] {
  const byId = new Map([...old, ...next].map((s) => [s.id, s]));
  return [...byId.values()].sort((a, b) => a.start_seq - b.start_seq);
}

/** Mốc đứng trước tin nào: tin đầu tiên sau một chặng đã đóng, khi tin liền trước còn thuộc chặng đó hoặc cũ hơn. */
export function segmentDividers(segments: ThreadSegment[] | undefined, messages: Pick<MessageRow, "id" | "seq">[]) {
  const out = new Map<string, Divider>();
  const sorted = mergeSegments(segments);
  sorted.forEach((segment, i) => {
    const end = segment.end_seq;
    if (end === null) return;
    const at = messages.findIndex((m) => m.seq > end);
    if (at > 0) out.set(messages[at].id, { segment, number: i + 1, reason: sorted[i + 1]?.reason ?? null });
  });
  return out;
}

const strings = (v: unknown) => (Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : []);

/** `meta_json` hỏng hoặc sai kiểu thì coi như không có tệp và commit. */
export function segmentMeta(raw: string | null | undefined): { files: string[]; commits: string[] } {
  try {
    const meta = JSON.parse(raw ?? "") as { files?: unknown; commits?: unknown } | null;
    return { files: strings(meta?.files), commits: strings(meta?.commits) };
  } catch {
    return { files: [], commits: [] };
  }
}
