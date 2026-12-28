// Logic thuần cho huy hiệu tương thích: giờ VN, trùng tên MCP ngoài, hai pill, xác nhận 409.
import type { McpCli, McpExternal, McpLastProbe, McpStatus } from "./api";
import { compatVi as t } from "./text";

export const toolCount = (tools: string[] | number): number => (Array.isArray(tools) ? tools.length : tools);

export interface Pill { tone: "ok" | "warn" | "idle"; text: string }

const clock = new Intl.DateTimeFormat("en-GB", {
  timeZone: "Asia/Ho_Chi_Minh", day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit", hourCycle: "h23",
});

/** `HH:MM` giờ VN; thêm `DD/MM` nếu không phải hôm nay. Nhận giây hoặc mili giây. */
export function vnProbeTime(at: number, now = Date.now()): string {
  const parts = (ms: number) => Object.fromEntries(clock.formatToParts(ms).map((p) => [p.type, p.value]));
  const d = parts(at < 1e12 ? at * 1000 : at);
  const today = parts(now);
  const time = `${d.hour}:${d.minute}`;
  return d.day === today.day && d.month === today.month ? time : `${time} ${d.day}/${d.month}`;
}

/** Cảnh báo trùng tên với MCP cài ngoài, chỉ cho các CLI mà mục này dùng. */
export function externalClash(id: string, clis: McpCli[], external: McpExternal[] | undefined): string[] {
  const found = external?.filter((x) => x.name === id).flatMap((x) => x.clis) ?? [];
  const text = { agy: t.clashAgy, claude: t.clashClaude, codex: t.clashCodex };
  return (["agy", "claude", "codex"] as const).filter((c) => clis.includes(c) && found.includes(c)).map((c) => text[c]);
}

/** Pill tĩnh; `null` khi backend chưa gửi `compat` và không có cảnh báo nào (không tự nhận là hợp lệ). */
export function staticPill(item: McpStatus, clashes: string[]): Pill | null {
  const warnings = [
    ...(item.env_error ? [t.envError] : []),
    ...(item.compat?.warnings.map((w) => (w.cli === "all" || w.message.toLowerCase().includes(w.cli) ? w.message : `${w.cli}: ${w.message}`)) ?? []),
    ...clashes,
  ];
  if (warnings.length) return { tone: "warn", text: warnings.join(" · ") };
  if (!item.compat) return null;
  return item.compat.ok ? { tone: "ok", text: t.valid } : { tone: "warn", text: t.warn };
}

export function probePill(probe: McpLastProbe | null | undefined, now = Date.now()): Pill {
  if (!probe) return { tone: "idle", text: t.untested };
  if (!probe.ok) return { tone: "warn", text: t.probeFail(vnProbeTime(probe.tested_at, now)) };
  if (probe.slow_codex) return { tone: "warn", text: t.probeSlow(Math.round(probe.duration_ms / 1000)) };
  return { tone: "ok", text: t.probeOk(toolCount(probe.tools), vnProbeTime(probe.tested_at, now)) };
}

// Backend đánh dấu 409 trùng tên bằng tiền tố này; 409 khác (env, mcp.json hỏng) không được ép.
const CLASH = /^external_agy_conflict:\s*/;

/** Gửi thay đổi; nếu backend báo trùng tên MCP ngoài thì hỏi lại, đồng ý mới gửi kèm `force`. Trả `null` khi người dùng từ chối. */
export async function withForce<T>(send: (force?: true) => Promise<T>, ask: (message: string) => boolean): Promise<T | null> {
  try {
    return await send();
  } catch (e) {
    const err = e as { status?: number; message?: string };
    if (err.status !== 409 || !CLASH.test(err.message ?? "")) throw e;
    if (!ask(t.confirmForce((err.message ?? "").replace(CLASH, "")))) return null;
    return send(true);
  }
}
