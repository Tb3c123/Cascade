import type { CliSessionRow } from "../api/types";

/** Cache của claude hết hạn sau 1 giờ nghỉ; dưới 100 nghìn token thì nạp lại không đáng kể. */
const COLD_AFTER_SECS = 3600;
const COLD_MIN_TOKENS = 100_000;

/** Phiên đã nguội mà ngữ cảnh lớn: trả về số token sẽ nạp lại và thời gian đã nghỉ. */
export function coldContext(s: Pick<CliSessionRow, "cli" | "ctx_tokens" | "updated_at"> | undefined, nowSec: number) {
  if (s?.cli !== "claude" || !s.ctx_tokens || s.ctx_tokens < COLD_MIN_TOKENS) return null;
  const idle = nowSec - s.updated_at;
  if (idle < COLD_AFTER_SECS) return null;
  const hours = Math.floor(idle / 3600);
  return { tokens: s.ctx_tokens, rest: hours < 24 ? `${hours} giờ` : `${Math.floor(hours / 24)} ngày` };
}
