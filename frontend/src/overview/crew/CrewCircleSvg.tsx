import { useId } from "react";
import type { CrewSnapshot } from "./crewApi";
import { type Flow, LEAD, type Seat, TABLE, flowLabel, layoutSeats, recentFlows } from "./crewModel";

const TONES = ["claude", "codex", "agy", "lead"] as const;
const STATE_TEXT = { working: "● đang làm", done: "✓ xong", error: "! lỗi", standby: "" };

/** Lead giao việc thì theo màu CLI người nhận; trao đổi ngang hàng và leo thang dùng màu xanh. */
const flowTone = (f: Flow) => (f.from.name === LEAD && f.to.cli ? f.to.cli : "lead");

function SeatNode({ seat, r, live }: { seat: Seat; r: number; live: boolean }) {
  const working = live && seat.state === "working";
  const idle = seat.state === "standby" && seat.name !== LEAD;
  const status = !live && seat.state === "working" ? "" : STATE_TEXT[seat.state];
  return (
    <g className={`cw-seat cw-${seat.cli ?? "lead"}${idle ? " idle" : ""}${seat.state === "error" ? " error" : ""}`}>
      <title>{`${seat.name} · ${seat.role}${seat.cli ? ` · ${seat.cli}` : ""}`}</title>
      {working && <circle className="cw-ring" cx={seat.x} cy={seat.y} r={r + 6} />}
      <circle className="cw-face" cx={seat.x} cy={seat.y} r={r} />
      <text className="cw-name" x={seat.x} y={seat.y - 1}>{seat.name.slice(0, 8)}</text>
      <text className="cw-role" x={seat.x} y={seat.y + 8}>{seat.role}</text>
      {status && <text className="cw-state" x={seat.x} y={seat.y + r + 10}>{status}</text>}
    </g>
  );
}

export function CrewCircleSvg({ crew }: { crew: CrewSnapshot }) {
  const uid = useId().replace(/:/g, "");
  const live = crew.session.status === "active";
  const seats = layoutSeats(crew.members);
  const r = seats.length > 8 ? 15 : 18;
  const flows = recentFlows(crew.messages, seats, r);
  const last = flows[flows.length - 1];
  const label = last ? flowLabel(last.msg) : "";
  const width = Math.min(200, label.length * 4.6 + 14);

  return (
    <div className="cw-stage">
      <div className="cw-legend" aria-label="Chú thích màu CLI">
        {TONES.slice(0, 3).map((t) => (
          <b key={t} className={`cw-${t}`}><i className="cw-dot" />{t}</b>
        ))}
      </div>
      <svg className="cw-svg" viewBox="0 0 360 210" role="img" aria-label={`Bàn tròn ${seats.length} ghế${label ? `, mới nhất: ${label}` : ""}`}>
        <defs>
          {TONES.map((t) => (
            <marker key={t} id={`${uid}-${t}`} className={`cw-${t}`} viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" markerUnits="userSpaceOnUse" orient="auto">
              <path className="cw-head" d="M0 1L7 4L0 7z" />
            </marker>
          ))}
        </defs>
        <ellipse className="cw-table" {...TABLE} />
        {flows.map((f) => (
          <path key={f.msg.id} d={f.d} markerEnd={`url(#${uid}-${flowTone(f)})`}
            className={`cw-flow cw-${flowTone(f)}${f === last ? " latest" : ""}${live ? " live" : ""}`} />
        ))}
        {seats.map((s) => <SeatNode key={s.name} seat={s} r={r} live={live} />)}
        {last && (
          <g className={`cw-label cw-${flowTone(last)}`}>
            <rect x={TABLE.cx - width / 2} y={TABLE.cy - 9} width={width} height={15} rx={7} />
            <text x={TABLE.cx} y={TABLE.cy + 1}>{label}</text>
          </g>
        )}
      </svg>
    </div>
  );
}
