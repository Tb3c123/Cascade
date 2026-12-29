import type { CliName } from "../api/types";
import { ctxText } from "./text";
import type { ContextBreakdown, ContextCliDetail } from "./types";

export const CLI_ORDER: CliName[] = ["claude", "agy", "codex"];
export const CLI_TITLE: Record<CliName, string> = { claude: "Claude", agy: "agy", codex: "Codex" };
export const THRESHOLDS = [0, 100_000, 140_000, 200_000, 250_000, 400_000];

/** 199.400 → "199,4K"; 1.000.000 → "1M". */
export function shortTokens(n: number): string {
  const fmt = (v: number) => v.toLocaleString("vi-VN", { maximumFractionDigits: 1 });
  if (n < 1000) return String(Math.round(n));
  return n < 999_950 ? `${fmt(n / 1000)}K` : `${fmt(n / 1_000_000)}M`;
}

export const usedPct = (used: number | null, window: number) =>
  used === null || window <= 0 ? null : Math.min(100, Math.round((used / window) * 100));

export function thresholdLabel(setting: number, limit?: number): string {
  if (setting > 0) return shortTokens(setting);
  return limit ? `${ctxText.auto} (${shortTokens(limit)})` : ctxText.auto;
}

/** Danh sách chọn, giữ cả giá trị lạ đang lưu để không hiện sai. */
export const thresholdOptions = (current: number) =>
  THRESHOLDS.includes(current) ? THRESHOLDS : [...THRESHOLDS, current].sort((a, b) => a - b);

export type Level = "none" | "ok" | "warn" | "danger";

/** Cảnh báo theo mốc tự làm mới: từ 85% mốc là sắp chạm. */
export function ctxLevel(d: Pick<ContextCliDetail, "used" | "rotate"> | undefined): Level {
  if (!d || d.used === null) return "none";
  const limit = d.rotate.limit;
  if (limit <= 0) return "ok";
  if (d.used >= limit) return "danger";
  return d.used >= limit * 0.85 ? "warn" : "ok";
}

/** Luôn đủ 3 thẻ theo thứ tự cố định. */
export const orderClis = (clis: ContextCliDetail[]) =>
  CLI_ORDER.map((cli) => clis.find((c) => c.cli === cli)).filter((c): c is ContextCliDetail => !!c);

/** Claude đã mở phiên, chưa có số đo thật và không chạy lượt thì đo nền (đang đo dở thì máy chủ gộp yêu cầu). */
export const needsMeasure = (d: ContextCliDetail | undefined) =>
  !!d && d.cli === "claude" && d.has_session && d.state !== "running" && d.breakdown?.source !== "measured";

export type Tone = "chat" | "mcp" | "tools" | "prompt" | "extra" | "buffer" | "free";

export function toneOf(kind: string): Tone {
  const k = kind.toLowerCase();
  if (/free/.test(k)) return "free";
  if (/buffer|autocompact/.test(k)) return "buffer";
  if (/mcp/.test(k)) return "mcp";
  if (/prompt/.test(k)) return "prompt";
  if (/tool/.test(k)) return "tools";
  if (/skill|memory|agent|plugin/.test(k)) return "extra";
  return "chat";
}

export interface Segment {
  tone: Tone;
  pct: number;
  label: string;
}

/** Các đoạn của thanh: phần còn lại của rãnh chính là "Còn trống". */
export function segments(used: number | null, window: number, breakdown: ContextBreakdown | null): Segment[] {
  if (window <= 0) return [];
  const parts = (breakdown?.categories ?? [])
    .map((c) => ({ tone: toneOf(c.kind), label: c.label, tokens: c.tokens ?? 0 }))
    .filter((c) => c.tone !== "free" && c.tokens > 0);
  if (!parts.length && used) parts.push({ tone: "chat", label: ctxText.chip, tokens: used });
  let left = 100;
  return parts.map(({ tone, label, tokens }) => {
    const pct = Math.min(left, (tokens / window) * 100);
    left -= pct;
    return { tone, label, pct };
  });
}

export const summaryOf = ({ groups }: ContextCliDetail) =>
  ctxText.summary(groups.mcp.length, groups.skills.length, groups.plugins.length, groups.memory.length);

export function sourceLabel(d: ContextCliDetail): string {
  if (d.breakdown?.source === "measured") return ctxText.measured;
  if (d.cli === "claude" || d.used === null) return ctxText.allEstimated;
  return ctxText.estimated;
}

export function agoText(at: number, now: number): string {
  const d = Math.max(0, now - at);
  if (d < 3600) return `${Math.max(1, Math.floor(d / 60))} phút`;
  return d < 86_400 ? `${Math.floor(d / 3600)} giờ` : `${Math.floor(d / 86_400)} ngày`;
}

export function footLines(d: ContextCliDetail, now: number): string[] {
  const { limit, remaining } = d.rotate;
  const out: string[] = [];
  if (d.has_session && limit > 0 && remaining !== null) out.push(remaining > 0 ? ctxText.remaining(shortTokens(remaining)) : ctxText.due);
  if (d.last_compacted_at) out.push(ctxText.compactedAgo(agoText(d.last_compacted_at, now)));
  if (d.segment) out.push(ctxText.segment(d.segment));
  return out;
}
