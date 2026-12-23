// Tính toán thuần cho Bàn tròn: vị trí ghế, đường đi của tin, nhãn.
import type { CrewCli, CrewMember, CrewMessage } from "./crewApi";

export const LEAD = "Arthur";

export const TABLE = { cx: 180, cy: 110, rx: 128, ry: 58 };

const ROLES: Record<string, string> = {
  lead: "Lead", "pm-lead": "Lead", architect: "Architect", backend: "Backend",
  frontend: "UI", qa: "QA", review: "Review", docs: "Docs", reporter: "Report",
};

export function shortRole(role: string): string {
  const key = role.trim().toLowerCase().replace(/^dev-/, "");
  return ROLES[key] ?? key.slice(0, 10);
}

export interface Seat {
  name: string;
  role: string;
  /** null khi Lead không nằm trong danh sách thành viên. */
  cli: CrewCli | null;
  state: CrewMember["state"];
  x: number;
  y: number;
}

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** Arthur ở đỉnh bàn, các ghế còn lại chia đều quanh elip theo chiều kim đồng hồ. */
export function layoutSeats(members: CrewMember[]): Seat[] {
  const lead = members.find((m) => same(m.name, LEAD));
  const others = members.filter((m) => m !== lead);
  const total = others.length + 1;
  const head = { name: LEAD, role: "Lead", cli: lead?.cli ?? null, state: lead?.state ?? ("standby" as const) };
  const rest = others.map((m) => ({ name: m.name, role: shortRole(m.role), cli: m.cli, state: m.state }));
  return [head, ...rest].map((s, i) => {
    const a = -Math.PI / 2 + (2 * Math.PI * i) / total;
    return { ...s, x: Math.round(TABLE.cx + TABLE.rx * Math.cos(a)), y: Math.round(TABLE.cy + TABLE.ry * Math.sin(a)) };
  });
}

const FLOW_KINDS = new Set(["assign", "handoff", "bugfix", "escalate"]);

export interface Flow {
  msg: CrewMessage;
  from: Seat;
  to: Seat;
  d: string;
}

/** Đường cong lệch về bên trái chiều đi, nên A→B và B→A không đè lên nhau. */
function curve(a: Seat, b: Seat, gap: number): string {
  const len = Math.hypot(b.x - a.x, b.y - a.y) || 1;
  const qx = (a.x + b.x) / 2 + ((b.y - a.y) / len) * 18;
  const qy = (a.y + b.y) / 2 - ((b.x - a.x) / len) * 18;
  const trim = (p: Seat) => {
    const l = Math.hypot(qx - p.x, qy - p.y) || 1;
    return `${(p.x + ((qx - p.x) / l) * gap).toFixed(1)} ${(p.y + ((qy - p.y) / l) * gap).toFixed(1)}`;
  };
  return `M${trim(a)} Q${qx.toFixed(1)} ${qy.toFixed(1)} ${trim(b)}`;
}

/** Tối đa 4 tin điều phối gần nhất, cũ trước mới sau; cùng chiều chỉ giữ tin mới nhất. */
export function recentFlows(messages: CrewMessage[], seats: Seat[], radius: number): Flow[] {
  const seat = (name: string) => seats.find((s) => same(s.name, name));
  const out = new Map<string, Flow>();
  for (let i = messages.length - 1; i >= 0 && out.size < 4; i--) {
    const msg = messages[i];
    const from = seat(msg.from_name);
    const to = seat(msg.to_name);
    const key = `${msg.from_name}>${msg.to_name}`;
    if (!FLOW_KINDS.has(msg.kind) || !from || !to || from === to || out.has(key)) continue;
    out.set(key, { msg, from, to, d: curve(from, to, radius + 3) });
  }
  return [...out.values()].reverse();
}

export function flowLabel(m: CrewMessage): string {
  if (m.kind === "escalate") return `↑ leo thang · ${m.from_name} → ${m.to_name}`;
  const round = m.kind === "bugfix" ? ` (${m.round_no}/2)` : "";
  return `${m.from_name} → ${m.to_name}${round}`;
}
