import { useId } from "react";
import type { CrewSnapshot } from "./crewApi";
import { type Flow, LEAD, type Seat, flowLabel, labelSpot, layoutSeats, recentFlows, seatInitials, seatPill, tableFor } from "./crewModel";

const TONES = ["claude", "codex", "agy", "lead"] as const;

/** Lead giao việc thì theo màu CLI người nhận; trao đổi ngang hàng và leo thang dùng màu xanh. */
const flowTone = (f: Flow) => (f.from.name === LEAD && f.to.cli ? f.to.cli : "lead");

function SeatNode({ seat, r, total, live }: { seat: Seat; r: number; total: number; live: boolean }) {
  const { x, y, name } = seat;
  const lead = name === LEAD;
  const working = live && seat.state === "working";
  const idle = seat.state === "standby" && !lead;
  const size = lead ? r + 1 : r;
  const pill = seatPill(seat, total, live);
  const top = y + size + 4;
  return (
    <g className={`cw-seat cw-${seat.cli ?? "lead"}${working ? " working" : ""}${idle ? " idle" : ""}${seat.state === "error" ? " error" : ""}`}>
      <title>{`${name} · ${seat.role}${seat.cli ? ` · ${seat.cli}` : ""}`}</title>
      {working && <circle className="cw-ripple" cx={x} cy={y} r={size + 1} />}
      {working && <circle className="cw-ripple late" cx={x} cy={y} r={size + 1} />}
      <circle className="cw-core" cx={x} cy={y} r={size} />
      <text className="cw-initials" x={x} y={working ? y + 1 : y + 4}>{seatInitials(name)}</text>
      {working && [-7, 0, 7].map((dx) => <circle key={dx} className="cw-think" cx={x + dx} cy={y + 9} r={1.6} />)}
      <rect className="cw-pill" x={x - pill.width / 2} y={top} width={pill.width} height={15} rx={7.5} />
      <text className="cw-name" x={x} y={top + 10.5}>{pill.text}</text>
      {total <= 8 && !lead && <text className="cw-role" x={x} y={top + 24}>{seat.role}</text>}
    </g>
  );
}

export function CrewCircleSvg({ crew }: { crew: CrewSnapshot }) {
  const uid = useId().replace(/:/g, "");
  const live = crew.session.status === "active";
  const seats = layoutSeats(crew.members);
  const table = tableFor(seats.length);
  const r = seats.length > 8 ? 17 : 21;
  const flows = recentFlows(crew.messages, seats, r);
  const last = flows[flows.length - 1];
  const label = last ? flowLabel(last.msg) : "";
  const width = Math.min(200, label.length * 4.6 + 14);
  const [lx, ly] = labelSpot(flows, seats, r, width);
  const pathId = (f: Flow) => `${uid}-p${f.msg.id}`;

  return (
    <div className={`cw-stage${live ? " live" : ""}`}>
      <div className="cw-legend" aria-label="Chú thích màu CLI">
        {TONES.slice(0, 3).map((t) => (
          <b key={t} className={`cw-${t}`}><i className="cw-dot" />{t}</b>
        ))}
      </div>
      <svg className="cw-svg" viewBox="0 0 420 255" role="img" aria-label={`Bàn tròn ${seats.length} ghế${label ? `, mới nhất: ${label}` : ""}`}>
        <defs>
          {TONES.map((t) => (
            <marker key={t} id={`${uid}-${t}`} className={`cw-${t}`} viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" markerUnits="userSpaceOnUse" orient="auto">
              <path className="cw-head" d="M0 1L7 4L0 7z" />
            </marker>
          ))}
        </defs>
        <ellipse className="cw-table" {...table} />
        <ellipse className="cw-orbit" {...table} />
        {flows.map((f) => (
          <path key={f.msg.id} id={pathId(f)} d={f.d} markerEnd={`url(#${uid}-${flowTone(f)})`}
            className={`cw-flow cw-${flowTone(f)}${f === last ? " latest" : ""}`} />
        ))}
        {live && flows.slice(-2).map((f) => (
          <circle key={f.msg.id} className={`cw-pkt cw-${flowTone(f)}`} r={f === last ? 3.5 : 2.6}>
            <animateMotion dur={f === last ? "1.7s" : "2.8s"} repeatCount="indefinite">
              <mpath href={`#${pathId(f)}`} />
            </animateMotion>
          </circle>
        ))}
        {seats.map((s) => <SeatNode key={s.name} seat={s} r={r} total={seats.length} live={live} />)}
        {last && (
          <g className={`cw-label cw-${flowTone(last)}`}>
            <rect x={lx - width / 2} y={ly - 9} width={width} height={17} rx={8.5} />
            <text x={lx} y={ly + 2}>{label}</text>
          </g>
        )}
      </svg>
    </div>
  );
}
