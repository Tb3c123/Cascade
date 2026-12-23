import { useState } from "react";
import type { CrewMember, CrewSnapshot } from "./crewApi";
import { LEAD, shortRole } from "./crewModel";

interface LogRow {
  key: string;
  name: string;
  text: string;
  live: boolean;
  dim: boolean;
}

const IDLE_TEXT = { working: "đang chạy…", standby: "tạm nghỉ (0 token)", done: "đã xong", error: "gặp lỗi" };

/** Mỗi ghế một dòng trạng thái (ghế đang chạy lên đầu), rồi tới tin trao đổi mới nhất trước. */
function buildRows(crew: CrewSnapshot): LogRow[] {
  const live = crew.session.status === "active";
  const running = (m: CrewMember) => live && m.state === "working";
  const seats = [...crew.members].sort((a, b) => Number(running(b)) - Number(running(a)));
  const thinking = seats.map((m) => ({
    key: m.id,
    name: m.name,
    text: m.thinking_summary || (m.state === "working" && !live ? "chưa chạy" : IDLE_TEXT[m.state]),
    live: running(m),
    dim: !running(m),
  }));
  const talk = crew.messages.slice(-30).reverse().map((x) => ({
    key: x.id,
    name: x.from_name,
    text: `→ @${x.to_name}: ${x.content}`,
    live: false,
    dim: false,
  }));
  return [...thinking, ...talk];
}

export function CrewLogBox({ crew }: { crew: CrewSnapshot }) {
  const [open, setOpen] = useState<Set<string>>(new Set());
  const toggle = (key: string) =>
    setOpen((prev) => {
      const next = new Set(prev);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  const rows = buildRows(crew);
  const count = rows.filter((r) => r.live).length;
  const member = (name: string) => crew.members.find((m) => m.name.toLowerCase() === name.toLowerCase());

  return (
    <div className="cw-log" role="log" aria-label="Log và suy nghĩ của Bàn tròn">
      <div className="cw-loghead">
        <span>LIVE LOG &amp; THINKING</span>
        {count > 0 && <span className="cw-count">● {count} đang chạy</span>}
      </div>
      {rows.map((r) => {
        const m = member(r.name);
        const role = m ? shortRole(m.role) : r.name === LEAD ? "Lead" : "";
        const expanded = open.has(r.key);
        return (
          <button key={r.key} type="button" aria-expanded={expanded} onClick={() => toggle(r.key)}
            className={`cw-row cw-${m?.cli ?? "lead"}${r.dim ? " dim" : ""}${expanded ? " open" : ""}`}>
            <i className={`cw-dot${r.live ? " blink" : ""}`} />
            <b>{role ? `${r.name} · ${role}` : r.name}</b>
            <span>{r.text}</span>
          </button>
        );
      })}
    </div>
  );
}
