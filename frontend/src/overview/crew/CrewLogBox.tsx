import { useState } from "react";
import type { CrewSnapshot } from "./crewApi";
import { KIND_LABEL, isRunning, seatActivity, sortSeats, vnClock } from "./crewLog";
import { shortRole } from "./crewModel";

/** Khối 1: trạng thái trực tiếp từng ghế. Khối 2: nhật ký làm việc, mới nhất trên cùng. */
export function CrewLogBox({ crew }: { crew: CrewSnapshot }) {
  const [open, setOpen] = useState<Set<string>>(new Set());
  const toggle = (key: string) =>
    setOpen((prev) => {
      const next = new Set(prev);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  const live = crew.session.status === "active";
  const messages = [...crew.messages].reverse();

  return (
    <>
      <section className="cw-log" aria-label="Trạng thái ghế">
        <div className="cw-loghead"><span>TRẠNG THÁI GHẾ</span></div>
        {sortSeats(crew.members, live).map((m) => {
          const running = isRunning(m, live);
          return (
            <div key={m.id} className={`cw-seatrow cw-${m.cli}${running ? "" : " dim"}`}>
              <i className={`cw-dot${running ? " blink" : ""}`} />
              <b>{m.name} · {shortRole(m.role)} <small>{m.cli}</small></b>
              <span>{seatActivity(m, live)}</span>
            </div>
          );
        })}
      </section>
      <div className="cw-log" role="log" aria-label="Nhật ký làm việc của Bàn tròn">
        <div className="cw-loghead">
          <span>NHẬT KÝ LÀM VIỆC</span>
          <span>{messages.length} sự kiện</span>
        </div>
        {messages.length === 0 && (
          <p className="cw-logempty">Chưa có nhật ký — sẽ tự cập nhật khi bạn duyệt trong chat và đội bắt đầu chạy.</p>
        )}
        {messages.map((x) => {
          const expanded = open.has(x.id);
          return (
            <button key={x.id} type="button" aria-expanded={expanded} onClick={() => toggle(x.id)}
              className={`cw-entry${expanded ? " open" : ""}`}>
              <span className="cw-entryhead">
                <em className={`cw-kind ${x.kind}`}>{KIND_LABEL[x.kind]}</em>
                <b>{x.from_name} → {x.to_name}</b>
                <time>{vnClock(x.created_at)}</time>
              </span>
              <span className="cw-entrytext">{x.content}</span>
            </button>
          );
        })}
      </div>
    </>
  );
}
