import type { ToolLogEntry } from "../../api/types";

export type ToolState = "ok" | "bad" | "running";

export function toolState(phase: string): ToolState {
  if (/error|fail/i.test(phase)) return "bad";
  return /done|complete|success|finish|ended/i.test(phase) ? "ok" : "running";
}

/** Ghép sự kiện công cụ vào danh sách: giữ tên và giờ bắt đầu cũ, ghi giờ kết thúc khi xong. */
export function mergeTool(list: ToolLogEntry[] = [], e: ToolLogEntry): ToolLogEntry[] {
  const ended_at = toolState(e.phase) === "running" ? undefined : e.at;
  const at = list.findIndex((t) => t.tool_id === e.tool_id);
  const prev = list[at];
  if (!prev) return [...list, { ...e, started_at: ended_at ? undefined : e.at, ended_at }];
  // agy có lúc dùng lại một mã cho lần gọi mới: giữ dòng cũ, mở dòng mới.
  if (prev.ended_at && !ended_at) {
    const kept = list.map((t, i) => (i === at ? { ...t, tool_id: `${t.tool_id}#${list.length}` } : t));
    return [...kept, { ...e, started_at: e.at }];
  }
  const merged = {
    ...e,
    name: e.name || prev.name,
    summary: e.summary || prev.summary,
    started_at: prev.started_at,
    ended_at: prev.ended_at ?? ended_at,
  };
  return list.map((t, i) => (i === at ? merged : t));
}

const secs = (ms: number) => (Math.max(0, ms) / 1000).toFixed(1).replace(".", ",");

export function toolDuration(t: ToolLogEntry): string {
  return t.started_at && t.ended_at ? `${secs(t.ended_at - t.started_at)}s` : "";
}

/** Từ lúc công cụ đầu tiên bắt đầu tới lúc công cụ cuối cùng xong; rỗng khi chưa đo được. */
export function totalDuration(tools: ToolLogEntry[]): string {
  const starts = tools.flatMap((t) => t.started_at ?? []);
  const ends = tools.flatMap((t) => t.ended_at ?? []);
  return starts.length && ends.length ? secs(Math.max(...ends) - Math.min(...starts)) : "";
}
