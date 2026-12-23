// Tính toán thuần cho Bàn tròn: vị trí ghế, đường đi của tin, nhãn.
import type { CrewCli, CrewMember, CrewMessage } from "./crewApi";

export const LEAD = "Arthur";

export const TABLE = { cx: 210, cy: 126, rx: 136, ry: 70 };

export const tableFor = (total: number) =>
  total > 8 ? { cx: TABLE.cx, cy: TABLE.cy, rx: 152, ry: 82 } : TABLE;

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

/** 2 ký tự giữa ghế: "tv-ui" → "TV", "core-api" → "CA", "Arthur" → "AR". */
export function seatInitials(name: string): string {
  const parts = name.split(/[\s_.-]+/).filter(Boolean);
  const [a = "?", b] = parts;
  return (a.length > 2 && b ? a[0] + b[0] : a.slice(0, 2)).toUpperCase();
}

const clip = (text: string, max: number) => (text.length > max ? `${text.slice(0, max - 1)}…` : text);
const SUFFIX = { working: " · làm", done: " · ✓", error: " · !", standby: "" };

/** Chữ trên thẻ dưới ghế và độ rộng thẻ (font mono ≈ 0.6em mỗi ký tự ở cỡ 8.2). */
export function seatPill(seat: Seat, total: number, live: boolean): { text: string; width: number } {
  let suffix = !live && seat.state === "working" ? "" : SUFFIX[seat.state];
  if (seat.name === LEAD) suffix = seat.state === "error" ? " · !" : " · Lead";
  const text = clip(seat.name, total > 8 ? 7 : 11) + suffix;
  return { text, width: Math.ceil(text.length * 5 + 10) };
}

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** Arthur ở đỉnh bàn, các ghế còn lại chia đều quanh elip theo chiều kim đồng hồ. */
export function layoutSeats(members: CrewMember[]): Seat[] {
  const lead = members.find((m) => same(m.name, LEAD));
  const others = members.filter((m) => m !== lead);
  const total = others.length + 1;
  const head = { name: LEAD, role: "Lead", cli: lead?.cli ?? null, state: lead?.state ?? ("standby" as const) };
  const rest = others.map((m) => ({ name: m.name, role: shortRole(m.role), cli: m.cli, state: m.state }));
  const t = tableFor(total);
  return [head, ...rest].map((s, i) => {
    const a = -Math.PI / 2 + (2 * Math.PI * i) / total;
    return { ...s, x: Math.round(t.cx + t.rx * Math.cos(a)), y: Math.round(t.cy + t.ry * Math.sin(a)) };
  });
}

const FLOW_KINDS = new Set(["assign", "handoff", "bugfix", "escalate"]);

export interface Flow {
  msg: CrewMessage;
  from: Seat;
  to: Seat;
  d: string;
  /** Điểm lấy mẫu dọc cung, để đặt nhãn né mũi tên. */
  points: [number, number][];
}

/** Đường cong lệch về bên trái chiều đi, nên A→B và B→A không đè lên nhau. */
function curve(a: Seat, b: Seat, gap: number): Pick<Flow, "d" | "points"> {
  const len = Math.hypot(b.x - a.x, b.y - a.y) || 1;
  const qx = (a.x + b.x) / 2 + ((b.y - a.y) / len) * 18;
  const qy = (a.y + b.y) / 2 - ((b.x - a.x) / len) * 18;
  const trim = (p: Seat): [number, number] => {
    const l = Math.hypot(qx - p.x, qy - p.y) || 1;
    return [p.x + ((qx - p.x) / l) * gap, p.y + ((qy - p.y) / l) * gap];
  };
  const [p0, p1] = [trim(a), trim(b)];
  const at = (t: number, i: 0 | 1, q: number) => (1 - t) ** 2 * p0[i] + 2 * t * (1 - t) * q + t * t * p1[i];
  const points = Array.from({ length: 25 }, (_, k): [number, number] => [at(k / 24, 0, qx), at(k / 24, 1, qy)]);
  const xy = (x: number, y: number) => `${x.toFixed(1)} ${y.toFixed(1)}`;
  return { d: `M${xy(...p0)} Q${xy(qx, qy)} ${xy(...p1)}`, points };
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
    out.set(key, { msg, from, to, ...curve(from, to, radius + 3) });
  }
  return [...out.values()].reverse();
}

export function flowLabel(m: CrewMessage): string {
  if (m.kind === "escalate") return `↑ leo thang · ${m.from_name} → ${m.to_name}`;
  const round = m.kind === "bugfix" ? ` (${m.round_no}/2)` : "";
  return `${m.from_name} → ${m.to_name}${round}`;
}

/** Vị trí trong lòng bàn, ưu tiên phía trên-trái. */
const SPOTS: [number, number][] = [
  [150, 108], [270, 108], [150, 146], [270, 146], [210, 126], [210, 150], [210, 112],
];

/** Chọn chỗ đặt nhãn ít đè nhất: cung mới nhất nặng nhất, rồi tới ghế, rồi cung cũ. */
export function labelSpot(flows: Flow[], seats: Seat[], r: number, width: number): [number, number] {
  const cost = ([x, y]: [number, number]) => {
    const hit = ([px, py]: [number, number]) => Math.abs(px - x) < width / 2 + 3 && Math.abs(py - y) < 13;
    const arcs = flows.reduce((n, f, i) => n + f.points.filter(hit).length * (i === flows.length - 1 ? 100 : 10), 0);
    const covered = seats.filter((s) => Math.abs(s.x - x) < width / 2 + Math.max(r, 46) && y > s.y - r - 9 && y < s.y + r + 38);
    return arcs + covered.length * 60;
  };
  return SPOTS.reduce((best, spot) => (cost(spot) < cost(best) ? spot : best));
}
