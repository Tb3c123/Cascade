// Ghép kết quả nút Kiểm tra vào danh mục đang hiển thị.
import type { McpLastProbe, McpProbe, McpView } from "./api";

export function lastProbeOf(p: McpProbe, now = Date.now()): McpLastProbe {
  return {
    ok: p.ok,
    tools: p.tools,
    duration_ms: p.duration_ms ?? 0,
    tested_at: p.tested_at ?? Math.floor(now / 1000),
    slow_codex: p.slow_codex ?? false,
  };
}

export function withProbe(view: McpView, id: string, probe: McpProbe): McpView {
  const last_probe = lastProbeOf(probe);
  const mark = <T extends { id: string }>(x: T) => (x.id === id ? { ...x, last_probe } : x);
  return { ...view, items: view.items.map(mark), custom: view.custom.map(mark) };
}
